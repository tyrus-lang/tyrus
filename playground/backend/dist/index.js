import Fastify from "fastify";
import cors from "@fastify/cors";
import mongodb from "@fastify/mongodb";
import rateLimit from "@fastify/rate-limit";
import helmet from "@fastify/helmet";
import { playgroundRoutes } from "./routes.js";
// Node's built-in .env loader (stable since v20.6, no `dotenv` dependency
// needed). Unlike `dotenv`'s config(), this throws if the file is missing —
// which is expected in production, where real env vars are injected by the
// process manager/container instead of a checked-in .env file.
try {
    process.loadEnvFile();
}
catch (err) {
    if (err.code !== "ENOENT")
        throw err;
}
const app = Fastify({
    logger: true,
    // Only trust X-Forwarded-For when it comes from the loopback interface —
    // i.e. from the nginx reverse proxy in front of this process (see
    // playground/deploy/nginx.conf). Without this, any direct client can set
    // its own X-Forwarded-For and spoof a different IP on every request,
    // which fully defeats per-IP rate limiting.
    trustProxy: "127.0.0.1",
});
await app.register(helmet, {
    // CSP is served by nginx for the frontend (playground/deploy/nginx.conf);
    // the API itself does not serve HTML, so it gets a locked-down CSP too
    // (belt and suspenders) rather than helmet's browser-app defaults.
    contentSecurityPolicy: {
        directives: {
            defaultSrc: ["'self'"],
            scriptSrc: ["'self'"],
            styleSrc: ["'self'", "'unsafe-inline'"],
            imgSrc: ["'self'", "data:"],
            fontSrc: ["'self'"],
            connectSrc: ["'self'"],
            workerSrc: ["'self'", "blob:"],
            frameSrc: ["'none'"],
            objectSrc: ["'none'"],
            baseUri: ["'self'"],
            formAction: ["'none'"],
        },
    },
    referrerPolicy: { policy: "no-referrer" },
    // The API returns application/wasm, application/octet-stream and JSON —
    // never cross-origin-embedded resources, so COEP/CORP defaults are fine.
});
await app.register(cors, {
    origin: ["https://playground.tyruslang.org", "http://localhost:3000"],
});
await app.register(rateLimit, {
    global: false, // applied per-route below, since /compile needs a tighter limit than /playground
});
await app.register(mongodb, {
    url: process.env.MONGO_URI || "mongodb://localhost:27017",
    database: process.env.DB_NAME || "tyrus_playground",
});
app.addHook("onReady", async () => {
    const db = app.mongo.db;
    const collection = db.collection("playgrounds");
    await collection.createIndex({ shortId: 1 }, { unique: true });
    await collection.createIndex({ expiresAt: 1 }, { expireAfterSeconds: 0 });
    app.log.info("MongoDB indexes created");
});
await app.register(playgroundRoutes, { prefix: "/api" });
const port = parseInt(process.env.PORT || "3001", 10);
// Default to loopback-only: the nginx reverse proxy (playground/deploy/nginx.conf)
// is the only intended entry point in production, and it also runs on the same
// host. Binding 0.0.0.0 by default would let this process be reached directly,
// bypassing nginx's TLS, CSP, and static-asset layer entirely. Override via HOST
// only if you have your own reverse proxy setup that requires it.
const host = process.env.HOST || "127.0.0.1";
try {
    await app.listen({ port, host });
    app.log.info(`Playground backend listening on ${host}:${port}`);
}
catch (err) {
    app.log.error(err);
    process.exit(1);
}
//# sourceMappingURL=index.js.map