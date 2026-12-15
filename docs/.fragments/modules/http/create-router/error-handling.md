```tyrus
import { createRouter, HttpError, HttpReply, HttpRouter, HttpServer, HttpStatus } from "tyrus:http";

interface ApiError {
    code: string;
    message: string;
}

interface ItemParams {
    id: i64;
}

interface Item {
    id: i64;
    name: string;
}

const main = (): void => {
    const app: HttpRouter = createRouter();

    app.get("/items/:id", {
        params: ItemParams,
        response: { 200: Item, 404: ApiError },
        handler: (request, reply) => {
            const itemId: i64 = request.params.id;

            if (itemId > 100) {
                reply.status(HttpStatus.NotFound).send({ code: "item_not_found", message: "Item not found" });
                return;
            }
            reply.status(HttpStatus.Ok).send({ id: itemId, name: "Keyboard" });
        },
    });

    app.get("/items/:id/custom-error", {
        params: ItemParams,
        response: { 404: ApiError },
        handler: (request, reply) => {
            reply.status(HttpStatus.NotFound).send({ code: "item_missing", message: "Item not found" });
        },
    });

    const server = app.listen(3000) onfail {
        printError(`${server.code}: ${server.message}`);
    };
};
```
