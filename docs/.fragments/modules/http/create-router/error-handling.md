```tyrus
import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";

interface NotFoundResponse {
    error: string;
}

const app: HttpRouter = createRouter();

app.get("/items/:id", {
    response: { 200: NotFoundResponse, 404: NotFoundResponse },
    handler: (request, reply) => {
        const itemId: i64 = request.params.id;

        if (itemId > 100) {
            reply.status(HttpStatus.NotFound).send({ error: "Item not found" });
            return;
        }

        reply.status(HttpStatus.Ok).send({ error: "" });
    },
});
```
