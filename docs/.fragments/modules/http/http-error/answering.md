```tyrus
import { createRouter, HttpReply, HttpRouter, HttpStatus } from "tyrus:http";

interface User {
    id: string;
}

interface UserParams {
    id: string;
}

interface ApiError {
    code: string;
    message: string;
}

const app: HttpRouter = createRouter();

app.get("/users/:id", {
    params: UserParams,
    response: { 200: User, 404: ApiError },
    handler: (request, reply) => {
        if (request.params.id === "1") {
            reply.status(HttpStatus.Ok).send({ id: "1" });
        } else {
            reply.status(HttpStatus.NotFound).send({ code: "user_not_found", message: "User not found" });
        }
    },
});
```
