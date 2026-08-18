import { config } from "dotenv";
import Fastify from "fastify";
import cors from "@fastify/cors";
import mongodb from "@fastify/mongodb";
import { playgroundRoutes } from "./routes.js";
config();
const app = Fastify({ logger: true });
await app.register(cors, {
    origin: ["https://playground.tyruslang.org", "http://localhost:3000"],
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
try {
    await app.listen({ port, host: "0.0.0.0" });
    app.log.info(`Playground backend listening on port ${port}`);
}
catch (err) {
    app.log.error(err);
    process.exit(1);
}
//# sourceMappingURL=index.js.map