---
title: HttpReply
description: API de reply HTTP tipada para controllers tyrus.
---

# HttpReply

`HttpReply<T>` es el objeto de response tipado usado por controllers HTTP.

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

## Uso

```tyrus
reply.status(status: HttpStatus).send(body: T): void
```

`controller-must-send-response` valida que caminos exitosos del controller envíen una respuesta.
