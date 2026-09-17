```tyrus
import { createRouter, HttpError, HttpRouter, HttpStatus } from "tyrus:http";

interface ApiError {
    message: string;
}

const app: HttpRouter = createRouter();

app.get("/items/:id", {
    response: { 404: ApiError },
    handler: (request, reply) => {
        const itemId: i64 = request.params.id;

        if (itemId > 100) {
            reply.status(HttpStatus.NotFound).send({ message: "Item not found" });
            return;
        }
    },
});

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```
