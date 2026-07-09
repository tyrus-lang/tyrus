---
title: HttpReply
description: API de reply HTTP tipada para controllers rsts.
---

# HttpReply

`HttpReply<T>` é o objeto de response tipado usado por controllers HTTP.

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

## Uso

```typescript
reply.status(status: HttpStatus).send(body: T): void
```

`controller-must-send-response` valida que caminhos de sucesso do controller enviem uma resposta.
