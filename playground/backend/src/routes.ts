import type { FastifyInstance, FastifyRequest, FastifyReply } from "fastify";
import { randomBytes } from "node:crypto";
import { execFile } from "node:child_process";
import { writeFile, readFile, mkdtemp, rm, readdir, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { getCollection, type Playground, type CreatePlaygroundRequest } from "./models.js";

const rateLimitMap = new Map<string, { count: number; resetAt: number }>();
const RATE_LIMIT_WINDOW_MS = 60_000;
const RATE_LIMIT_MAX_REQUESTS = 10;
const RATE_LIMIT_MAX_COMPILES = 5;

function checkRateLimit(ip: string, max?: number): boolean {
  const now = Date.now();
  const limit = max ?? RATE_LIMIT_MAX_REQUESTS;
  const entry = rateLimitMap.get(ip);

  if (!entry || now > entry.resetAt) {
    rateLimitMap.set(ip, { count: 1, resetAt: now + RATE_LIMIT_WINDOW_MS });
    return true;
  }

  if (entry.count >= limit) {
    return false;
  }

  entry.count++;
  return true;
}

function generateShortId(): string {
  return randomBytes(6)
    .toString("base64url")
    .slice(0, 8);
}

function validateShortId(shortId: string): boolean {
  return /^[a-zA-Z0-9_-]{6,12}$/.test(shortId);
}

function getClientIp(request: FastifyRequest): string {
  const forwarded = request.headers["x-forwarded-for"];
  if (typeof forwarded === "string") {
    return forwarded.split(",")[0].trim();
  }
  return request.ip || "unknown";
}

export async function playgroundRoutes(app: FastifyInstance) {
  app.post<{ Body: CreatePlaygroundRequest }>("/playground", async (request, reply) => {
    const ip = getClientIp(request);
    if (!checkRateLimit(ip)) {
      return reply.status(429).send({ error: "Too many requests. Try again in a minute." });
    }

    const { code, permanent = false, encoding = "none" } = request.body;

    if (!code || typeof code !== "string") {
      return reply.status(400).send({ error: "code is required and must be a string" });
    }

    const trimmed = code.trim();
    if (trimmed.length === 0) {
      return reply.status(400).send({ error: "code must not be empty" });
    }

    if (trimmed.length > 8192) {
      return reply.status(400).send({ error: "code exceeds maximum length (8KB)" });
    }

    if (permanent) {
      const authHeader = request.headers.authorization;
      if (!authHeader?.startsWith("Bearer ")) {
        return reply.status(401).send({ error: "Authorization required for permanent snippets" });
      }
      const token = authHeader.slice(7);
      const expectedToken = process.env.PLAYGROUND_ADMIN_TOKEN;
      if (!expectedToken || token !== expectedToken) {
        return reply.status(403).send({ error: "Invalid admin token" });
      }
    }

    const db = app.mongo.db!;
    const collection = getCollection(db);

    const shortId = generateShortId();
    const createdAt = new Date();
    const expiresAt = permanent ? null : new Date(createdAt.getTime() + 30 * 24 * 60 * 60 * 1000);

    const playground: Playground = {
      shortId,
      code: trimmed,
      encoding: encoding === "gzip" ? "gzip" : "none",
      permanent: !!permanent,
      createdAt,
      expiresAt,
    };

    await collection.insertOne(playground);

    app.log.info({ shortId, permanent }, "Playground created");

    return reply.status(201).send({
      url: `https://playground.tyruslang.org/s/${shortId}`,
      shortId,
    });
  });

  app.get<{ Params: { shortId: string } }>("/playground/:shortId", async (request, reply) => {
    const { shortId } = request.params;

    if (!validateShortId(shortId)) {
      return reply.status(400).send({ error: "Invalid shortId format" });
    }

    const db = app.mongo.db!;
    const collection = getCollection(db);

    const playground = await collection.findOne({ shortId });

    if (!playground) {
      return reply.status(404).send({ error: "Snippet not found" });
    }

    return reply
      .header("X-Encoding", playground.encoding)
      .header("Cache-Control", "public, max-age=86400")
      .send({ code: playground.code, encoding: playground.encoding });
  });

  app.delete<{ Params: { shortId: string } }>(
    "/playground/:shortId",
    async (request, reply) => {
      const { shortId } = request.params;

      if (!validateShortId(shortId)) {
        return reply.status(400).send({ error: "Invalid shortId format" });
      }

      const authHeader = request.headers.authorization;
      if (!authHeader?.startsWith("Bearer ")) {
        return reply.status(401).send({ error: "Authorization required" });
      }

      const token = authHeader.slice(7);
      const expectedToken = process.env.PLAYGROUND_ADMIN_TOKEN;

      if (!expectedToken || token !== expectedToken) {
        return reply.status(403).send({ error: "Invalid admin token" });
      }

      const db = app.mongo.db!;
      const collection = getCollection(db);

      const result = await collection.deleteOne({ shortId });

      if (result.deletedCount === 0) {
        return reply.status(404).send({ error: "Snippet not found" });
      }

      app.log.info({ shortId }, "Playground deleted");

      return reply.status(204).send();
    }
  );

  // ── Compile endpoint ──────────────────────────────────────────────────────

  const TYRUS_BIN = process.env.TYRUS_BIN || "tyrus";
  const COMPILE_TIMEOUT_MS = 30_000;
  const MAX_CODE_SIZE = 8192;

  app.post<{ Body: { code: string } }>(
    "/playground/compile",
    async (request, reply) => {
      const ip = getClientIp(request);
      if (!checkRateLimit(ip, RATE_LIMIT_MAX_COMPILES)) {
        return reply.status(429).send({ error: "Too many compile requests. Try again in a minute." });
      }

      const { code } = request.body;

      if (!code || typeof code !== "string") {
        return reply.status(400).send({ error: "code is required and must be a string" });
      }

      const trimmed = code.trim();
      if (trimmed.length === 0) {
        return reply.status(400).send({ error: "code must not be empty" });
      }

      if (trimmed.length > MAX_CODE_SIZE) {
        return reply.status(400).send({ error: `code exceeds maximum length (${MAX_CODE_SIZE} bytes)` });
      }

      let tmpDir: string;
      try {
        tmpDir = await mkdtemp(join(tmpdir(), "tyrus-playground-"));
      } catch {
        return reply.status(500).send({ error: "Failed to create temporary directory" });
      }

      const mainFile = join(tmpDir, "src", "main.tyr");
      const targetDir = join(tmpDir, "target");
      const tyrusJson = join(tmpDir, "tyrus.json");

      try {
        await mkdir(join(tmpDir, "src"), { recursive: true });
        await writeFile(join(tmpDir, "tyrus.json"), JSON.stringify({
          project: { name: "playground", version: "0.1.0", target: "script" },
          scripts: {},
          dependencies: {}
        }), "utf-8");
        await writeFile(mainFile, trimmed, "utf-8");

        const result = await new Promise<{ ok: boolean; stdout: string; stderr: string }>(
          (resolve) => {
            execFile(
              TYRUS_BIN,
              ["build", "--compile-target", "wasm", "--sandbox"],
              { cwd: tmpDir, timeout: COMPILE_TIMEOUT_MS, maxBuffer: 1024 * 1024 },
              (error, stdout, stderr) => {
                if (error) {
                  resolve({ ok: false, stdout: stdout?.toString() || "", stderr: stderr?.toString() || error.message });
                } else {
                  resolve({ ok: true, stdout: stdout?.toString() || "", stderr: stderr?.toString() || "" });
                }
              }
            );
          }
        );

        if (!result.ok) {
          app.log.warn({ stderr: result.stderr }, "Compilation failed");
          return reply.status(422).send({
            error: "Compilation failed",
            diagnostics: result.stderr || result.stdout,
          });
        }

        let wasmBytes: Buffer;
        try {
          const files = await readdir(targetDir);
          const wasmFile = files.find((f) => f.endsWith(".wasm"));
          if (!wasmFile) {
            return reply.status(500).send({ error: "Compiled WASM file not found" });
          }
          wasmBytes = await readFile(join(targetDir, wasmFile));
        } catch {
          return reply.status(500).send({ error: "Compiled WASM file not found" });
        }

        return reply
          .header("Content-Type", "application/wasm")
          .header("Cache-Control", "no-store")
          .send(wasmBytes);
      } catch (err) {
        app.log.error(err, "Compilation error");
        return reply.status(500).send({ error: "Internal compilation error" });
      } finally {
        await rm(tmpDir, { recursive: true, force: true }).catch(() => {});
      }
    }
  );
}
