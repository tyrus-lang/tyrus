```tyrus
import { createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

const main = (): void => {
    const app: HttpRouter = createRouter();

    app.get("/health", {
        response: {
            200: HealthResponse
        },
        handler: (request, reply) => {
            reply.status(HttpStatus.Ok).send({ ok: true });
        }
    });

    const server = app.listen(3333) onfail {
        printError(`${server.code}: ${server.message}`);
    };
    print(`Listening on port ${server.port()}`);
};
```
