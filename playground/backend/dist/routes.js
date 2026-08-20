import { randomBytes, createHash, timingSafeEqual } from "node:crypto";
import { execFile } from "node:child_process";
import { writeFile, readFile, mkdtemp, rm, readdir, mkdir, access } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { getCollection } from "./models.js";
// Rate limiting is handled by @fastify/rate-limit (registered globally with
// global: false in index.ts, applied per-route via `config.rateLimit` below).
// It correctly uses Fastify's own `request.ip` — which only honors
// X-Forwarded-For when `trustProxy` matches (see index.ts) — instead of a
// hand-rolled IP parse, and its store does not leak memory the way an
// unbounded Map with no eviction would.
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
    // Full SHA-256, not truncated: this is a cache key, and a shortened hash
    // trades the birthday bound down from 2^128 to whatever bit count is kept
    // for no real benefit (Map key length is irrelevant to lookup cost).
    return createHash("sha256").update(code).digest("hex");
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
// Hashing both sides to a fixed-length digest before comparing avoids leaking
// the admin token's length (a plain `!==` or a raw timingSafeEqual, which
// throws on mismatched buffer lengths, both let an attacker learn the exact
// token length before even reaching a byte-by-byte timing attack).
function isValidAdminToken(token) {
    const expectedToken = process.env.PLAYGROUND_ADMIN_TOKEN;
    if (!expectedToken)
        return false;
    const expectedHash = createHash("sha256").update(expectedToken).digest();
    const actualHash = createHash("sha256").update(token).digest();
    return timingSafeEqual(expectedHash, actualHash);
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
// Every tyrus:* module with any capability beyond pure computation is blocked,
// not just the ones with an obvious runtime stub today. tyrus:http and
// tyrus:tasks are stubbed to fail in tyrus-runtime-wasm right now, but this
// filter is defense-in-depth independent of the runtime's current state: if
// either module ever grows a real (non-stub) implementation, this list must
// not have to be remembered and updated in lockstep — it blocks the whole
// capability surface up front. tyrus:crypto is blocked too even though it
// cannot reach the network or disk, since hashing/signing primitives running
// inside a public, anonymous sandbox invite abuse (e.g. as a free compute
// oracle) unrelated to the "no I/O" threat model the other modules address.
const FORBIDDEN_MODULES = [
    "tyrus:fs",
    "tyrus:net",
    "tyrus:process",
    "tyrus:os",
    "tyrus:crypto",
    "tyrus:http",
    "tyrus:tasks",
];
const DEGRADED_MEMORY_LIMIT_BYTES = 768 * 1024 * 1024; // 768 MB virtual (ulimit -v counts thread stacks; nsjail is required for tight limits in production)
let nsjailAvailable = null;
async function detectNsjail(log) {
    if (nsjailAvailable !== null)
        return nsjailAvailable;
    try {
        await access(getNsjailBin());
        nsjailAvailable = true;
    }
    catch {
        nsjailAvailable = false;
        // This is a silent, significant weakening of the sandbox (ulimit alone
        // instead of nsjail's namespace isolation, no-network, and no-/proc
        // guarantees) — it must be loud, not just a code comment, so an operator
        // notices before "the playground compiles user code with a much weaker
        // sandbox than intended" becomes a surprise in production.
        log.warn({ nsjailBin: getNsjailBin() }, "nsjail not found — falling back to degraded ulimit-only sandboxing for " +
            "compilation. Install nsjail and set NSJAIL_BIN before deploying to production.");
    }
    return nsjailAvailable;
}
async function compileTyrusCode(code, log) {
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
        const useNsjail = await detectNsjail(log);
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
// Security headers (CSP, X-Content-Type-Options, X-Frame-Options,
// Referrer-Policy, HSTS, etc.) are set globally by @fastify/helmet, registered
// once in index.ts — not duplicated per-route here.
function codeSizeExceeded(code) {
    // MAX_CODE_SIZE is a byte budget; comparing `.length` (UTF-16 code units)
    // lets a string full of multi-byte characters slip past with more actual
    // bytes on disk/in the request body than the limit intends.
    return Buffer.byteLength(code, "utf8") > MAX_CODE_SIZE;
}
// Parses the compiler's rustc-style diagnostic text (see AGENTS.md: "code
// frame with ^^^^", `at <path>:<line>:<col>`, optional `help:`) into
// structured, client-safe diagnostics. Deliberately drops the `at <path>...`
// line's path component — that path is the server's temp directory
// (playground/backend `mkdtemp`), and must never reach the client.
function parseDiagnostics(stderr) {
    const blocks = stderr.split(/(?=^error\[E\d+\]:)/m).filter((block) => block.trim());
    const diagnostics = [];
    for (const block of blocks) {
        const header = block.match(/^error\[(E\d+)\]:\s*(.+)$/m);
        if (!header)
            continue;
        const location = block.match(/^at .*?:(\d+):(\d+)\s*$/m);
        const help = block.match(/^help:\s*(.+)$/m);
        diagnostics.push({
            code: header[1],
            message: header[2].trim(),
            line: location ? parseInt(location[1], 10) : 0,
            column: location ? parseInt(location[2], 10) : 0,
            ...(help ? { help: help[1].trim() } : {}),
        });
    }
    return diagnostics;
}
// ── Routes ─────────────────────────────────────────────────────────────────
export async function playgroundRoutes(app) {
    // ── Health check ────────────────────────────────────────────────────────
    app.get("/health", async (_request, reply) => {
        return reply.send({ status: "ok", cache: compileCache.size });
    });
    // ── Share: create snippet ──────────────────────────────────────────────
    app.post("/playground", { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } }, async (request, reply) => {
        const { code, permanent = false, encoding = "none" } = request.body;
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
    app.get("/playground/:shortId", { config: { rateLimit: { max: 100, timeWindow: "1 minute" } } }, async (request, reply) => {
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
    app.delete("/playground/:shortId", { config: { rateLimit: { max: 5, timeWindow: "1 minute" } } }, async (request, reply) => {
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
    app.post("/playground/compile", { config: { rateLimit: { max: 10, timeWindow: "1 minute" } } }, async (request, reply) => {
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
        for (const mod of FORBIDDEN_MODULES) {
            // `\s*` (not `\s+`): the tyrus lexer does not require whitespace
            // between `from` and the module string (`from"tyrus:fs"` tokenizes
            // identically to `from "tyrus:fs"`), so requiring it here let a
            // no-space import slip past this filter entirely.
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
        }
        catch (err) {
            if (err instanceof CompilationError) {
                // Full stderr (which may include the server's temp directory path)
                // is logged server-side only. The client gets structured
                // diagnostics with no path component — see parseDiagnostics.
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
    });
}
//# sourceMappingURL=routes.js.map