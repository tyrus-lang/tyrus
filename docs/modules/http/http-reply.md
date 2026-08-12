---
title: HttpReply
description: Typed HTTP reply API for tyrus controllers.
---

# HttpReply

`HttpReply<T>` is the typed response object used by HTTP controllers.

Controllers may return `void` or `Promise<void>`. Async inline controllers infer `Promise<void>` when the return annotation is omitted, and the HTTP runtime waits for settlement before finalizing the response. The single-send and complete-success-path checks include code on both sides of `await`.

## Usage

<SignatureBlock>reply.status(status: HttpStatus).send(body: T): void</SignatureBlock>



```tyrus
import { HttpStatus } from "tyrus:http";

interface UserResponse {
    id: i64;
    email: string;
}

export function showUser(reply: HttpReply<UserResponse>): void {
    reply.status(HttpStatus.Ok).send({
        id: 1,
        email: "ada@example.com",
    });
}
```
`controller-must-send-response` validates that controller success paths send a response.
