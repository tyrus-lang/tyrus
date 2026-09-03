---
title: HttpReply
description: API de reply HTTP tipada para controllers tyrus.
---

# HttpReply

`HttpReply<T>` es el objeto de response tipado usado por controllers HTTP.

Los controllers pueden retornar `void` o `Promise<void>`. Los controllers async inline infieren `Promise<void>` cuando se omite la anotación de retorno, y el runtime HTTP espera su finalización antes de cerrar la respuesta. Las verificaciones de envío único y de todos los caminos exitosos incluyen código a ambos lados de `await`.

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
Los schemas de respuesta de error pertenecen a la aplicación. Un service debe devolver datos de dominio o lanzar un error de dominio; un controller o un futuro límite de errores lo mapea a un status HTTP y a este cuerpo de respuesta declarado.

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

`controller-must-send-response` valida que caminos exitosos del controller envíen una respuesta.
