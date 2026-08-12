---
title: HttpReply
description: API de reply HTTP tipada para controllers tyrus.
---

# HttpReply

`HttpReply<T>` é o objeto de response tipado usado por controllers HTTP.

Controllers podem retornar `void` ou `Promise<void>`. Controllers assíncronos inline inferem `Promise<void>` quando a anotação de retorno é omitida, e o runtime HTTP aguarda a conclusão antes de finalizar a resposta. As verificações de envio único e de todos os caminhos de sucesso incluem código nos dois lados de `await`.

## Uso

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
`controller-must-send-response` valida que caminhos de sucesso do controller enviem uma resposta.
