```tyrus
import { createRouter, HttpError, HttpRouter, HttpServer, ServerOptions } from "tyrus:http";

const startServer = (): HttpServer => {
    const app: HttpRouter = createRouter();

    try {
        return app.start(3000, { host: "127.0.0.1", shutdownTimeout: "10s" });
    } catch (error: HttpError) {
        console.error(`${error.code}: ${error.message}`);
        process.exit(1);
    }
};

const main = async (): Promise<void> => {
    const server: HttpServer = startServer();
    console.log(server.port());
    await server.close();
};
```
