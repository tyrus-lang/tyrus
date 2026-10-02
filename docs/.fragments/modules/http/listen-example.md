```tyrus
import { createRouter, HttpError, HttpRouter, HttpServer } from "tyrus:http";

const main = async (): Promise<void> => {
    const app: HttpRouter = createRouter();

    try {
        const server: HttpServer = app.start(3000);
        print(`Server listening on port ${server.port()}`);
        await server.closed();
    } catch (error: HttpError) {
        printError(`${error.code}: ${error.message}`);
    }
};
```
