```tyrus
import { createRouter, HttpError, HttpRouter, HttpServer, ServerOptions } from "tyrus:http";

const app: HttpRouter = createRouter();

const main = (): void => {
    const server: HttpServer = app.listen(3000, {
        host: "127.0.0.1",
        requestTimeout: "30s",
        maxConcurrentRequests: 1024,
        maxConnections: 4096,
        shutdownTimeout: "10s",
        logger: true,
    }) onfail {
        printError(`${server.code}: ${server.message}`);
        return;
    };
    print(`listening on port ${server.port()}`);
};
```
