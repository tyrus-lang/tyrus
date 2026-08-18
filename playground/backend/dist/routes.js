import { randomBytes, createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { writeFile, readFile, mkdtemp, rm, readdir, mkdir, access } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { getCollection } from "./models.js";
// ── Rate Limiting ──────────────────────────────────────────────────────────
const rateLimitMap = new Map();
const RATE_LIMIT_WINDOW_MS = 60_000;
const RATE_LIMIT_MAX_REQUESTS = parseInt(process.env.RATE_LIMIT_MAX || "60", 10);
const RATE_LIMIT_MAX_COMPILES = parseInt(process.env.RATE_LIMIT_COMPILE_MAX || "20", 10);
function checkRateLimit(ip, max) {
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
// ── Compilation Cache (LRU) ───────────────────────────────────────────────
const CACHE_MAX_ENTRIES = 50;
const compileCache = new Map();
function cacheGet(codeHash) {
    const entry = compileCache.get(codeHash);
    if (entry) {
        // Move to end (most recently used) by re-inserting
        compileCache.delete(codeHash);
        compileCache.set(codeHash, entry);
    }
    return entry;
}
function cacheSet(codeHash, wasm) {
    if (compileCache.size >= CACHE_MAX_ENTRIES) {
        // Delete oldest (first) entry
        const firstKey = compileCache.keys().next().value;
        compileCache.delete(firstKey);
    }
    compileCache.set(codeHash, wasm);
}
function hashcode(code) {
    return createHash("sha256").update(code).digest("hex").slice(0, 16);
}
// ── Helpers ────────────────────────────────────────────────────────────────
function generateShortId() {
    return randomBytes(6)
        .toString("base64url")
        .slice(0, 8);
}
function validateShortId(shortId) {
    return /^[a-zA-Z0-9_-]{6,12}$/.test(shortId);
}
function getClientIp(request) {
    const forwarded = request.headers["x-forwarded-for"];
    if (typeof forwarded === "string") {
        return forwarded.split(",")[0].trim();
    }
    return request.ip || "unknown";
}
// ── Compilation with nsjail + ulimit ───────────────────────────────────────
function getTyrusBin() {
    return process.env.TYRUS_BIN || "tyrus";
}
function getNsjailBin() {
    return process.env.NSJAIL_BIN || "/usr/bin/nsjail";
}
const COMPILE_TIMEOUT_MS = 10_000;
const MAX_CODE_SIZE = 8192;
const FORBIDDEN_MODULES = ["tyrus:fs", "tyrus:net", "tyrus:process", "tyrus:os", "tyrus:crypto"];
const DEGRADED_MEMORY_LIMIT_BYTES = 768 * 1024 * 1024; // 768 MB virtual (ulimit -v counts thread stacks; nsjail is required for tight limits in production)
let nsjailAvailable = null;
async function detectNsjail() {
    if (nsjailAvailable !== null)
        return nsjailAvailable;
    try {
        await access(getNsjailBin());
        nsjailAvailable = true;
    }
    catch {
        nsjailAvailable = false;
    }
    return nsjailAvailable;
}
async function compileTyrusCode(code) {
    // Check cache first
    const codeHash = hashcode(code);
    const cached = cacheGet(codeHash);
    if (cached) {
        return cached;
    }
    const tmpDir = await mkdtemp(join(tmpdir(), "tyrus-playground-"));
    try {
        await mkdir(join(tmpDir, "src"), { recursive: true });
        await writeFile(join(tmpDir, "tyrus.json"), JSON.stringify({
            project: { name: "playground", version: "0.1.0" },
            scripts: {},
            dependencies: {},
        }), "utf-8");
        await writeFile(join(tmpDir, "src", "main.tyr"), code, "utf-8");
        const useNsjail = await detectNsjail();
        const result = await new Promise((resolve) => {
            if (useNsjail) {
                // nsjail mode: ulimit + nsjail with bind mount
                const nsjailCmd = [
                    `ulimit -t 5`,
                    `ulimit -v 262144`,
                    `ulimit -u 1`,
                    `exec ${getNsjailBin()}`,
                    `-Mo`, `-N`,
                    `--disable_proc`,
                    `--user 65534`, `--group 65534`,
                    `--timeout 5`,
                    `--memory 128`,
                    `--cpus 1`,
                    `--pids 32`,
                    `-R ${tmpDir}:/work`,
                    `-w /work`,
                    `--`,
                    `${getTyrusBin()} build --compile-target wasm --sandbox`,
                ].join(" ");
                execFile("bash", ["-c", nsjailCmd], { timeout: COMPILE_TIMEOUT_MS, maxBuffer: 1024 * 1024 }, (error, stdout, stderr) => {
                    if (error) {
                        resolve({
                            ok: false,
                            stdout: stdout?.toString() || "",
                            stderr: stderr?.toString() || error.message,
                        });
                    }
                    else {
                        resolve({
                            ok: true,
                            stdout: stdout?.toString() || "",
                            stderr: stderr?.toString() || "",
                        });
                    }
                });
            }
            else {
                // Degraded mode: bash + ulimit to enforce memory/time limits
                const wrappedCmd = [
                    `ulimit -v $(( ${DEGRADED_MEMORY_LIMIT_BYTES} / 1024 ))`,
                    `ulimit -t 10`,
                    `exec ${getTyrusBin()} build --compile-target wasm --sandbox`,
                ].join(" && ");
                execFile("bash", ["-c", wrappedCmd], { cwd: tmpDir, timeout: COMPILE_TIMEOUT_MS, maxBuffer: 1024 * 1024 }, (error, stdout, stderr) => {
                    if (error) {
                        resolve({
                            ok: false,
                            stdout: stdout?.toString() || "",
                            stderr: stderr?.toString() || error.message,
                        });
                    }
                    else {
                        resolve({
                            ok: true,
                            stdout: stdout?.toString() || "",
                            stderr: stderr?.toString() || "",
                        });
                    }
                });
            }
        });
        if (!result.ok) {
            throw new CompilationError(result.stderr || result.stdout);
        }
        const targetDir = join(tmpDir, "target");
        const files = await readdir(targetDir);
        const wasmFile = files.find((f) => f.endsWith(".wasm"));
        if (!wasmFile) {
            throw new CompilationError("Compiled WASM file not found");
        }
        const wasm = await readFile(join(targetDir, wasmFile));
        cacheSet(codeHash, wasm);
        return wasm;
    }
    finally {
        await rm(tmpDir, { recursive: true, force: true }).catch(() => { });
    }
}
class CompilationError extends Error {
    constructor(message) {
        super(message);
        this.name = "CompilationError";
    }
}
// ── CSP Headers ────────────────────────────────────────────────────────────
const CSP_DIRECTIVES = [
    "default-src 'self'",
    "script-src 'self'",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data:",
    "font-src 'self'",
    "connect-src 'self'",
    "worker-src 'self' blob:",
    "frame-src 'none'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'none'",
].join("; ");
// ── Routes ─────────────────────────────────────────────────────────────────
export async function playgroundRoutes(app) {
    // CSP header on all API responses
    app.addHook("onSend", async (_request, reply) => {
        reply.header("Content-Security-Policy", CSP_DIRECTIVES);
        reply.header("X-Content-Type-Options", "nosniff");
        reply.header("X-Frame-Options", "DENY");
        reply.header("Referrer-Policy", "no-referrer");
    });
    // ── Health check ────────────────────────────────────────────────────────
    app.get("/health", async (_request, reply) => {
        return reply.send({ status: "ok", cache: compileCache.size });
    });
    // ── Share: create snippet ──────────────────────────────────────────────
    app.post("/playground", async (request, reply) => {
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
        if (trimmed.length > MAX_CODE_SIZE) {
            return reply.status(400).send({ error: `code exceeds maximum length (${MAX_CODE_SIZE} bytes)` });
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
        const db = app.mongo.db;
        const collection = getCollection(db);
        const shortId = generateShortId();
        const createdAt = new Date();
        const expiresAt = permanent ? null : new Date(createdAt.getTime() + 30 * 24 * 60 * 60 * 1000);
        const playground = {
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
    // ── Share: load snippet ────────────────────────────────────────────────
    app.get("/playground/:shortId", async (request, reply) => {
        const { shortId } = request.params;
        if (!validateShortId(shortId)) {
            return reply.status(400).send({ error: "Invalid shortId format" });
        }
        const db = app.mongo.db;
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
    // ── Share: delete snippet ──────────────────────────────────────────────
    app.delete("/playground/:shortId", async (request, reply) => {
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
        const db = app.mongo.db;
        const collection = getCollection(db);
        const result = await collection.deleteOne({ shortId });
        if (result.deletedCount === 0) {
            return reply.status(404).send({ error: "Snippet not found" });
        }
        app.log.info({ shortId }, "Playground deleted");
        return reply.status(204).send();
    });
    // ── Compile endpoint ──────────────────────────────────────────────────
    app.post("/playground/compile", async (request, reply) => {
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
        for (const mod of FORBIDDEN_MODULES) {
            const importRegex = new RegExp(`from\\s+["']${mod.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}["']`);
            if (importRegex.test(trimmed)) {
                return reply.status(403).send({
                    error: `Import of "${mod}" is not allowed in the playground`,
                });
            }
        }
        try {
            const startTime = Date.now();
            const wasmBytes = await compileTyrusCode(trimmed);
            const elapsed = Date.now() - startTime;
            app.log.info({ ip, wasmSize: wasmBytes.length, elapsed }, "Compilation succeeded");
            return reply
                .header("Content-Type", "application/wasm")
                .header("Cache-Control", "no-store")
                .send(wasmBytes);
        }
        catch (err) {
            if (err instanceof CompilationError) {
                app.log.warn({ ip, error: err.message }, "Compilation failed");
                return reply.status(422).send({
                    error: "Compilation failed",
                    diagnostics: err.message,
                });
            }
            app.log.error(err, "Internal compilation error");
            return reply.status(500).send({ error: "Internal compilation error" });
        }
    });
}
//# sourceMappingURL=routes.js.map