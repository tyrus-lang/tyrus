```tyrus
import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";

interface UserResponse {
    id: i64;
    name: string;
}

interface CreateUserInput {
    @minLength(2)
    name: string;

    @email()
    email: string;
}

const app: HttpRouter = createRouter();

// GET with path parameter
app.get("/users/:id", {
    response: { 200: UserResponse, 404: HttpError },
    handler: (request, reply) => {
        const userId: i64 = request.params.id;
        const user: UserResponse = { id: userId, name: "Ada" };
        reply.status(HttpStatus.Ok).send(user);
    },
});

// POST with validated body
app.post("/users", {
    response: { 201: UserResponse, 422: HttpError },
    handler: (request, reply) => {
        const input: CreateUserInput = request.body;
        const created: UserResponse = { id: 1, name: input.name };
        reply.status(HttpStatus.Created).send(created);
    },
});

// DELETE with no content
app.delete("/users/:id", {
    response: { 204: undefined },
    handler: (request, reply) => {
        reply.status(HttpStatus.NoContent).send();
    },
});

app.listen(3000);
```
