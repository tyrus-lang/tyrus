import { describe, it, beforeAll, afterAll, expect } from "vitest";
import Fastify from "fastify";
import mongodb from "@fastify/mongodb";
import cors from "@fastify/cors";
import { playgroundRoutes } from "./routes.js";
let app;
let mongoUri;
beforeAll(async () => {
    mongoUri = process.env.MONGO_URI || "mongodb://localhost:27017";
    app = Fastify({ logger: false });
    await app.register(cors);
    await app.register(mongodb, {
        url: mongoUri,
        database: "tyrus_playground_test",
    });
    app.addHook("onReady", async () => {
        const db = app.mongo.db;
        const collection = db.collection("playgrounds");
        await collection.createIndex({ shortId: 1 }, { unique: true });
        await collection.createIndex({ expiresAt: 1 }, { expireAfterSeconds: 0 });
    });
    await app.register(playgroundRoutes, { prefix: "/api" });
    await app.ready();
});
afterAll(async () => {
    if (app) {
        const db = app.mongo.db;
        await db.dropDatabase();
        await app.close();
    }
});
describe("POST /api/playground", () => {
    it("creates a snippet with valid code", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: {
                code: 'function main(): void {\n    print("Hello!");\n}',
                permanent: false,
            },
        });
        expect(response.statusCode).toBe(201);
        const body = response.json();
        expect(body).toHaveProperty("shortId");
        expect(body).toHaveProperty("url");
        expect(body.url).toContain(body.shortId);
    });
    it("rejects empty code", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: { code: "" },
        });
        expect(response.statusCode).toBe(400);
    });
    it("rejects missing code", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: {},
        });
        expect(response.statusCode).toBe(400);
    });
    it("rejects code exceeding 8KB", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: { code: "x".repeat(8193) },
        });
        expect(response.statusCode).toBe(400);
    });
    it("rejects permanent snippet without auth", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: {
                code: "print('test')",
                permanent: true,
            },
        });
        expect(response.statusCode).toBe(401);
    });
});
describe("GET /api/playground/:shortId", () => {
    let shortId;
    beforeAll(async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: {
                code: "print('hello')",
                permanent: false,
            },
        });
        shortId = response.json().shortId;
    });
    it("retrieves a snippet by shortId", async () => {
        const response = await app.inject({
            method: "GET",
            url: `/api/playground/${shortId}`,
        });
        expect(response.statusCode).toBe(200);
        const body = response.json();
        expect(body.code).toBe("print('hello')");
        expect(body.encoding).toBe("none");
    });
    it("returns 404 for non-existent shortId", async () => {
        const response = await app.inject({
            method: "GET",
            url: "/api/playground/nonexistent",
        });
        expect(response.statusCode).toBe(404);
    });
    it("rejects invalid shortId format", async () => {
        const response = await app.inject({
            method: "GET",
            url: "/api/playground/!!!invalid!!!",
        });
        expect(response.statusCode).toBe(400);
    });
});
describe("POST /api/playground/compile", () => {
    it("rejects missing code", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground/compile",
            payload: {},
        });
        expect(response.statusCode).toBe(400);
    });
    it("rejects empty code", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground/compile",
            payload: { code: "   " },
        });
        expect(response.statusCode).toBe(400);
    });
    it("rejects code exceeding 8KB", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground/compile",
            payload: { code: "x".repeat(8193) },
        });
        expect(response.statusCode).toBe(400);
        const body = response.json();
        expect(body.error).toContain("maximum size");
    });
    it("rejects a forbidden module import", async () => {
        const response = await app.inject({
            method: "POST",
            url: "/api/playground/compile",
            payload: { code: 'import { readFileSync } from "tyrus:fs";' },
        });
        expect(response.statusCode).toBe(403);
        const body = response.json();
        expect(body.error).toContain("tyrus:fs");
    });
    it("rejects a forbidden module import with no whitespace before the module string", async () => {
        // The tyrus lexer does not require whitespace between `from` and the
        // module string literal, so the filter must not either.
        const response = await app.inject({
            method: "POST",
            url: "/api/playground/compile",
            payload: { code: 'import { readFileSync } from"tyrus:fs";' },
        });
        expect(response.statusCode).toBe(403);
    });
    it("rejects every forbidden module in the capability surface", async () => {
        const modules = [
            "tyrus:fs",
            "tyrus:net",
            "tyrus:process",
            "tyrus:os",
            "tyrus:crypto",
            "tyrus:http",
            "tyrus:tasks",
        ];
        for (const mod of modules) {
            const response = await app.inject({
                method: "POST",
                url: "/api/playground/compile",
                payload: { code: `import { x } from "${mod}";` },
            });
            expect(response.statusCode).toBe(403);
        }
    });
});
describe("DELETE /api/playground/:shortId", () => {
    let shortId;
    beforeAll(async () => {
        process.env.PLAYGROUND_ADMIN_TOKEN = "test-token-123";
        const response = await app.inject({
            method: "POST",
            url: "/api/playground",
            payload: {
                code: "print('delete me')",
                permanent: false,
            },
        });
        shortId = response.json().shortId;
    });
    it("deletes a snippet with valid token", async () => {
        const response = await app.inject({
            method: "DELETE",
            url: `/api/playground/${shortId}`,
            headers: { authorization: "Bearer test-token-123" },
        });
        expect(response.statusCode).toBe(204);
        const getResponse = await app.inject({
            method: "GET",
            url: `/api/playground/${shortId}`,
        });
        expect(getResponse.statusCode).toBe(404);
    });
    it("rejects delete without auth", async () => {
        const response = await app.inject({
            method: "DELETE",
            url: `/api/playground/${shortId}`,
        });
        expect(response.statusCode).toBe(401);
    });
    it("rejects delete with wrong token", async () => {
        const response = await app.inject({
            method: "DELETE",
            url: `/api/playground/${shortId}`,
            headers: { authorization: "Bearer wrong-token" },
        });
        expect(response.statusCode).toBe(403);
    });
    it("returns 404 for already deleted snippet", async () => {
        const response = await app.inject({
            method: "DELETE",
            url: `/api/playground/${shortId}`,
            headers: { authorization: "Bearer test-token-123" },
        });
        expect(response.statusCode).toBe(404);
    });
});
//# sourceMappingURL=routes.test.js.map