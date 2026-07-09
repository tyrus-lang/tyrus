---
title: HttpReply
description: Typed HTTP reply API for rsts controllers.
---

# HttpReply

`HttpReply<T>` is the typed response object used by HTTP controllers.

```rsts
import { HttpStatus } from "rsts:http";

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

## Usage

```typescript
reply.status(status: HttpStatus).send(body: T): void
```

`controller-must-send-response` validates that controller success paths send a response.
