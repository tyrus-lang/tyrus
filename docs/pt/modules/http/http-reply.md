---
title: HttpReply
description: API de reply HTTP tipada para controllers tyrus.
---

# HttpReply

`HttpReply<T>` é o objeto de response tipado usado por controllers HTTP.

Controllers podem retornar `void` ou `Promise<void>`. Controllers assíncronos inline inferem `Promise<void>` quando a anotação de retorno é omitida, e o runtime HTTP aguarda a conclusão antes de finalizar a resposta. As verificações de envio único e de todos os caminhos de sucesso incluem código nos dois lados de `await`.

## Uso

```tyrus
import { HttpReply, HttpStatus } from "tyrus:http";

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
Os schemas de resposta de erro pertencem à aplicação. Um service deve retornar dados de domínio ou lançar um erro de domínio; um controller ou futura fronteira de erros o mapeia para um status HTTP e este corpo de resposta declarado.

```tyrus
import { HttpReply, HttpStatus } from "tyrus:http";

interface ApiError {
    message: string;
}

export function userNotFound(reply: HttpReply<ApiError>): void {
    reply.status(HttpStatus.NotFound).send({
        message: "User not found",
    });
}
```

`controller-must-send-response` valida que caminhos de sucesso do controller enviem uma resposta.
