import type { FastifyInstance, FastifyBaseLogger } from "fastify";
import { randomBytes, createHash, timingSafeEqual } from "node:crypto";
import { execFile } from "node:child_process";
import { writeFile, readFile, mkdtemp, rm, readdir, mkdir, access } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createGunzip } from "node:zlib";
import { getCollection, type Playground, type CreatePlaygroundRequest } from "./models.js";

const CACHE_MAX_ENTRIES = 50;
// A module's size depends on what the program uses: a `console.log` compiles to
// ~22 KB, one pulling in regex or the timezone database to well over a
// megabyte. Counting entries alone therefore says little about memory held, so
// the cache is bounded by both.
const CACHE_MAX_BYTES = 64 * 1024 * 1024;
const compileCache = new Map<string, Buffer>();
let compileCacheBytes = 0;

function cacheGet(codeHash: string): Buffer | undefined {
  const entry = compileCache.get(codeHash);
  if (entry) {
    compileCache.delete(codeHash);
    compileCache.set(codeHash, entry);
  }
  return entry;
}

function cacheEvictOldest(): void {
  const oldest = compileCache.keys().next();
  if (oldest.done) return;
  compileCacheBytes -= compileCache.get(oldest.value)?.byteLength ?? 0;
  compileCache.delete(oldest.value);
}

function cacheSet(codeHash: string, wasm: Buffer): void {
  // A single module larger than the whole budget would evict everything and
  // still not fit, so it is simply not cached.
  if (wasm.byteLength > CACHE_MAX_BYTES) return;

  while (
    compileCache.size >= CACHE_MAX_ENTRIES ||
    compileCacheBytes + wasm.byteLength > CACHE_MAX_BYTES
  ) {
    cacheEvictOldest();
  }

  compileCache.set(codeHash, wasm);
  compileCacheBytes += wasm.byteLength;
}

function hashcode(code: string): string {
  return createHash("sha256").update(code).digest("hex");
}

function generateShortId(): string {
  return randomBytes(6)
    .toString("base64url")
    .slice(0, 8);
}

function validateShortId(shortId: string): boolean {
  return /^[a-zA-Z0-9_-]{6,12}$/.test(shortId);
}

function isValidAdminToken(token: string): boolean {
  const expectedToken = process.env.PLAYGROUND_ADMIN_TOKEN;
  if (!expectedToken) return false;
  const expectedHash = createHash("sha256").update(expectedToken).digest();
  const actualHash = createHash("sha256").update(token).digest();
  return timingSafeEqual(expectedHash, actualHash);
}

function getTyrusBin(): string {
  return process.env.TYRUS_BIN || "tyrus";
}

function getNsjailBin(): string {
  return process.env.NSJAIL_BIN || "/usr/bin/nsjail";
}

const COMPILE_TIMEOUT_MS = 10_000;
const MAX_CODE_SIZE = 8192;
// Mirrors SANDBOX_FORBIDDEN_MODULES in crates/tyrus-core/src/module_loader.rs,
// which is the authoritative list. `tyrus:process` used to appear here and is
// gone because no such module exists — process information lives in the ambient
// `process` namespace, which cannot be filtered by import at all and is instead
// reported as unavailable at run time.
const FORBIDDEN_MODULES = [
  "tyrus:cli",
  "tyrus:crypto",
  "tyrus:fs",
  "tyrus:http",
  "tyrus:net",
  "tyrus:os",
  "tyrus:tasks",
];
const DEGRADED_MEMORY_LIMIT_BYTES = 768 * 1024 * 1024; // 768 MB virtual (ulimit -v counts thread stacks; nsjail is required for tight limits in production)

let nsjailAvailable: boolean | null = null;

async function detectNsjail(log: FastifyBaseLogger): Promise<boolean> {
  if (nsjailAvailable !== null) return nsjailAvailable;
  try {
    await access(getNsjailBin());
    nsjailAvailable = true;
  } catch {
    nsjailAvailable = false;

    log.warn(
      { nsjailBin: getNsjailBin() },
      "nsjail not found — falling back to degraded ulimit-only sandboxing for " +
        "compilation. Install nsjail and set NSJAIL_BIN before deploying to production."
    );
  }
  return nsjailAvailable;
}

async function compileTyrusCode(code: string, log: FastifyBaseLogger): Promise<Buffer> {
  const codeHash = hashcode(code);
  const cached = cacheGet(codeHash);

  if (cached) {
    return cached;
  }

  const tmpDir = await mkdtemp(join(tmpdir(), "tyrus-playground-"));

  try {
    await mkdir(join(tmpDir, "src"), { recursive: true });
    await writeFile(
      join(tmpDir, "tyrus.json"),
      JSON.stringify({
        project: { name: "playground", version: "0.1.0" },
        scripts: {},
        dependencies: {},
      }),
      "utf-8"
    );
    await writeFile(join(tmpDir, "src", "main.tyr"), code, "utf-8");

    const useNsjail = await detectNsjail(log);

    const result = await new Promise<{ ok: boolean; stdout: string; stderr: string }>(
      (resolve) => {
        if (useNsjail) {
          // Every element here is one *word* of a single command line, so they
          // are joined with spaces — except the leading `ulimit` calls, which
          // are separate commands and need `&&`. Joining the whole array with
          // spaces (as this once did) produced
          //   `ulimit -t 5 ulimit -v 262144 ulimit -u 1 exec nsjail ...`
          // which bash reads as one `ulimit` invocation: no limit was applied,
          // nsjail never ran, the compiler never ran, and the request failed
          // with "Compiled WASM file not found" for every valid program. The
          // fallback path below was the only one that ever worked.
          //
          // nsjail applies the real limits (--timeout/--memory/--cpus/--pids);
          // the ulimits are a second layer in case nsjail itself is
          // misconfigured. `ulimit -u` is deliberately absent: it caps
          // processes per *user*, and nsjail needs to fork, so a tight value
          // makes the jail fail to start rather than contain anything.
          const nsjailArgs = [
            getNsjailBin(),
            "-Mo",
            "-N",
            "--disable_proc",
            "--user 65534",
            "--group 65534",
            "--timeout 5",
            "--memory 128",
            "--cpus 1",
            "--pids 32",
            `-R ${tmpDir}:/work`,
            "-w /work",
            "--",
            `${getTyrusBin()} build --compile-target wasm --sandbox`,
          ].join(" ");
          const nsjailCmd = [
            "ulimit -t 5",
            "ulimit -v 262144",
            `exec ${nsjailArgs}`,
          ].join(" && ");

          execFile(
            "bash",
            ["-c", nsjailCmd],
            { timeout: COMPILE_TIMEOUT_MS, maxBuffer: 1024 * 1024 },
            (error, stdout, stderr) => {
              if (error) {
                resolve({
                  ok: false,
                  stdout: stdout?.toString() || "",
                  stderr: stderr?.toString() || error.message,
                });
              } else {
                resolve({
                  ok: true,
                  stdout: stdout?.toString() || "",
                  stderr: stderr?.toString() || "",
                });
              }
            }
          );
        } else {
          const wrappedCmd = [
            `ulimit -v $(( ${DEGRADED_MEMORY_LIMIT_BYTES} / 1024 ))`,
            `ulimit -t 10`,
            `exec ${getTyrusBin()} build --compile-target wasm --sandbox`,
          ].join(" && ");

          execFile(
            "bash",
            ["-c", wrappedCmd],
            { cwd: tmpDir, timeout: COMPILE_TIMEOUT_MS, maxBuffer: 1024 * 1024 },
            (error, stdout, stderr) => {
              if (error) {
                resolve({
                  ok: false,
                  stdout: stdout?.toString() || "",
                  stderr: stderr?.toString() || error.message,
                });
              } else {
                resolve({
                  ok: true,
                  stdout: stdout?.toString() || "",
                  stderr: stderr?.toString() || "",
                });
              }
            }
          );
        }
      }
    );

    if (!result.ok) {
      throw new CompilationError(result.stderr || result.stdout);
    }

    // A compiler that exits 0 without producing `target/` leaves `readdir` to
    // throw ENOENT, which used to surface as an opaque HTTP 500. Treat it as
    // what it is: the build did not produce an artifact.
    const targetDir = join(tmpDir, "target");
    const files = await readdir(targetDir).catch(() => [] as string[]);
    const wasmFile = files.find((f) => f.endsWith(".wasm"));

    if (!wasmFile) {
      throw new CompilationError(
        "The compiler exited successfully but produced no WASM module."
      );
    }

    const wasm = await readFile(join(targetDir, wasmFile));
    cacheSet(codeHash, wasm);

    return wasm;
  } finally {
    await rm(tmpDir, { recursive: true, force: true }).catch(() => {});
  }
}

class CompilationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "CompilationError";
  }
}

function codeSizeExceeded(code: string): boolean {
  return Buffer.byteLength(code, "utf8") > MAX_CODE_SIZE;
}

/// Bytes of actual source behind a stored payload.
///
/// A shared snippet may arrive gzipped and base64-encoded, and measuring *that*
/// measures the wrong thing: 1 MB of source compresses to about 4 KB, so it
/// sailed past an 8 KB limit and was stored and served in full — 129 times the
/// advertised cap. Decompression is bounded so a crafted payload cannot spend
/// unbounded memory proving it is too large.
async function decodedCodeSize(
  code: string,
  encoding: "gzip" | "none"
): Promise<number | null> {
  if (encoding === "none") {
    return Buffer.byteLength(code, "utf8");
  }

  let compressed: Buffer;
  try {
    compressed = Buffer.from(code, "base64");
  } catch {
    return null;
  }

  return new Promise((resolve) => {
    const inflate = createGunzip();
    let total = 0;
    let settled = false;

    const finish = (value: number | null) => {
      if (settled) return;
      settled = true;
      inflate.destroy();
      resolve(value);
    };

    inflate.on("data", (chunk: Buffer) => {
      total += chunk.byteLength;
      // Stop the moment it cannot pass, rather than inflating the rest.
      if (total > MAX_CODE_SIZE) finish(total);
    });
    inflate.on("end", () => finish(total));
    inflate.on("error", () => finish(null));
    inflate.end(compressed);
  });
}

interface Diagnostic {
  code: string;
  message: string;
  line: number;
  column: number;
  help?: string;
}

/// Strip the compile directory out of a message before it leaves the server.
///
/// Diagnostics quote the path they were produced from, which here is a
/// `mkdtemp` directory under the server's temp root. That says nothing useful
/// to the author and discloses server-side layout, so it is reduced to the file
/// name the author actually wrote.
function redactPaths(message: string): string {
  return message.replace(/\S*tyrus-playground-[^\s:]*\/(?:src\/)?/g, "");
}

function parseDiagnostics(stderr: string): Diagnostic[] {
  const blocks = stderr.split(/(?=^error\[E\d+\]:)/m).filter((block) => block.trim());
  const diagnostics: Diagnostic[] = [];

  for (const block of blocks) {
    const header = block.match(/^error\[(E\d+)\]:\s*(.+)$/m);
    if (!header) continue;

    const location = block.match(/^at .*?:(\d+):(\d+)\s*$/m);
    const help = block.match(/^help:\s*(.+)$/m);

    diagnostics.push({
      code: header[1],
      message: redactPaths(header[2].trim()),
      line: location ? parseInt(location[1], 10) : 0,
      column: location ? parseInt(location[2], 10) : 0,
      ...(help ? { help: redactPaths(help[1].trim()) } : {}),
    });
  }

  if (diagnostics.length > 0) {
    return diagnostics;
  }

  // Not every rejection carries a diagnostic code. A sandboxed build refusing a
  // capability module reports plain `error: module \`tyrus:fs\` is not
  // available...`, and reducing that to "Compilation failed" left the author
  // with no idea what was wrong — the one thing the message was written to say.
  for (const line of stderr.split("\n")) {
    const plain = line.match(/^error(?:\[\w+\])?:\s*(.+)$/);
    if (plain) {
      diagnostics.push({
        code: "E0000",
        message: redactPaths(plain[1].trim()),
        line: 0,
        column: 0,
      });
    }
  }

  return diagnostics;
}

export async function playgroundRoutes(app: FastifyInstance) {
  app.get("/health", async (_request, reply) => {
    return reply.send({ status: "ok", cache: compileCache.size });
  });

  app.post<{ Body: CreatePlaygroundRequest }>(
    "/playground",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
    async (request, reply) => {
    const { code, permanent = false, encoding = "none" } = request.body;

    if (!code || typeof code !== "string") {
      return reply.status(400).send({ error: "code is required and must be a string" });
    }

      const trimmed = code.trim();
      
    if (trimmed.length === 0) {
      return reply.status(400).send({ error: "code must not be empty" });
    }

    const storedEncoding: "gzip" | "none" = encoding === "gzip" ? "gzip" : "none";
    const sourceBytes = await decodedCodeSize(trimmed, storedEncoding);

    if (sourceBytes === null) {
      return reply.status(400).send({ error: "code is not a valid gzip payload" });
    }

    if (sourceBytes > MAX_CODE_SIZE) {
      return reply
        .status(400)
        .send({ error: `code exceeds maximum size (${MAX_CODE_SIZE} bytes)` });
    }

    if (permanent) {
      const authHeader = request.headers.authorization;

      if (!authHeader?.startsWith("Bearer ")) {
        return reply.status(401).send({ error: "Authorization required for permanent snippets" });
      }

      const token = authHeader.slice(7);

      if (!isValidAdminToken(token)) {
        return reply.status(403).send({ error: "Invalid admin token" });
      }
    }

    const db = app.mongo.db!;
    const collection = getCollection(db);

    const createdAt = new Date();
    const expiresAt = permanent ? null : new Date(createdAt.getTime() + 30 * 24 * 60 * 60 * 1000);

    // `shortId` is random and the index is unique, so a collision is possible
    // however unlikely. Retrying turns it into a non-event; letting the
    // duplicate-key error escape turned it into an HTTP 500 for a user who did
    // nothing wrong.
    let shortId = "";
    let inserted = false;

    for (let attempt = 0; attempt < 5 && !inserted; attempt += 1) {
      shortId = generateShortId();
      const playground: Playground = {
        shortId,
        code: trimmed,
        encoding: storedEncoding,
        permanent: !!permanent,
        createdAt,
        expiresAt,
      };

      try {
        await collection.insertOne(playground);
        inserted = true;
      } catch (err) {
        const isDuplicate = (err as { code?: number }).code === 11000;
        if (!isDuplicate) throw err;
        app.log.warn({ shortId }, "shortId collision, retrying");
      }
    }

    if (!inserted) {
      return reply.status(503).send({ error: "Could not allocate a snippet id, try again" });
    }

    app.log.info({ shortId, permanent }, "Playground created");

    // Built from the request rather than hardcoded: the previous literal
    // pointed every deployment — including a local one — at production.
    const origin = process.env.PLAYGROUND_ORIGIN
      ?? `${request.protocol}://${request.hostname}`;

    return reply.status(201).send({
      url: `${origin}/s/${shortId}`,
      shortId,
    });
  });

  app.get<{ Params: { shortId: string } }>(
    "/playground/:shortId",
    { config: { rateLimit: { max: 100, timeWindow: "1 minute" } } },
    async (request, reply) => {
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
    }
  );

  app.delete<{ Params: { shortId: string } }>(
    "/playground/:shortId",
    { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } },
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

      if (!isValidAdminToken(token)) {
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

  app.post<{ Body: { code: string } }>(
    "/playground/compile",
    { config: { rateLimit: { max: 10, timeWindow: "1 minute" } } },
    async (request, reply) => {
      const ip = request.ip;
      const { code } = request.body;

      if (!code || typeof code !== "string") {
        return reply.status(400).send({ error: "code is required and must be a string" });
      }

      const trimmed = code.trim();
      if (trimmed.length === 0) {
        return reply.status(400).send({ error: "code must not be empty" });
      }

      if (codeSizeExceeded(trimmed)) {
        return reply.status(400).send({ error: `code exceeds maximum size (${MAX_CODE_SIZE} bytes)` });
      }

      // Defence in depth only. The authority is `tyrus build --sandbox`, which
      // refuses these modules against *resolved* imports; this pattern matches
      // text, and text can be disguised (`from /* x */ "tyrus:fs"` slips
      // through). It stays because rejecting the obvious case here avoids
      // spawning a compiler at all, but it is no longer what makes the rule
      // hold.
      for (const mod of FORBIDDEN_MODULES) {
        const importRegex = new RegExp(`from\\s*["']${mod.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}["']`);

        if (importRegex.test(trimmed)) {
          return reply.status(403).send({
            error: `Import of "${mod}" is not allowed in the playground`,
          });
        }
      }

      try {
        const startTime = Date.now();
        const wasmBytes = await compileTyrusCode(trimmed, app.log);
        const elapsed = Date.now() - startTime;

        app.log.info({ ip, wasmSize: wasmBytes.length, elapsed }, "Compilation succeeded");

        return reply
          .header("Content-Type", "application/wasm")
          .header("Cache-Control", "no-store")
          .send(wasmBytes);
      } catch (err) {
        if (err instanceof CompilationError) {
          app.log.warn({ ip, stderr: err.message }, "Compilation failed");
          const diagnostics = parseDiagnostics(err.message);
          
          return reply.status(422).send({
            error: "Compilation failed",
            diagnostics: diagnostics.length > 0
              ? diagnostics
              : [{ code: "E0000", message: "Compilation failed", line: 0, column: 0 }],
          });
        }

        app.log.error(err, "Internal compilation error");
        return reply.status(500).send({ error: "Internal compilation error" });
      }
    }
  );
}
