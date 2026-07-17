```rsts
import { HttpReply, HttpStatus } from "rsts:http";

interface CreateUserInput {
    @email("invalid e-mail")
    email: string;

    @minLength(3)
    name: string;
}

interface CreatedUser {
    ok: boolean;
}

export const createUser = (request: EmptyRequest, reply: HttpReply<CreatedUser>): void => {
    reply.status(HttpStatus.Created).send({ ok: true });
};
```
