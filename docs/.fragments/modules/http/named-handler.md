```tyrus
// controllers/users.tyr
import { HttpReply, HttpStatus } from "tyrus:http";

export interface UserParams {
    id: string;
}

export interface UserResponse {
    id: string;
}

export interface ApiError {
    message: string;
}

export type GetUserRequest = {
    params: UserParams;
};

export const getUser = (request: GetUserRequest, reply: HttpReply<UserResponse | ApiError>): void => {
    if (request.params.id === "user-404") {
        return reply.status(HttpStatus.NotFound).send({ message: "User not found" });
    }

    reply.status(HttpStatus.Ok).send({ id: request.params.id });
};
```

```tyrus
// routes/users.tyr
import { createRouter, HttpRouter } from "tyrus:http";
import { ApiError, GetUserRequest, UserParams, UserResponse, getUser } from "#/controllers/users";

const app: HttpRouter = createRouter();

app.get("/users/:id", {
    params: UserParams,
    response: { 200: UserResponse, 404: ApiError },
    handler: getUser,
});

app.listen(3000);
```
