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

## Headers y cookies

Prepare los metadatos de la response antes de `status(...).send(...)`. `header(name, value)` sustituye un header, `appendHeader(name, value)` agrega otro valor, `removeHeader(name)` elimina valores definidos antes en el reply y `type(value)` define `Content-Type`.

```tyrus
import { CookieOptions, HttpReply, HttpStatus } from "tyrus:http";

interface UserResponse {
    id: i64;
}

export function listUsers(reply: HttpReply<UserResponse>): void {
    const cookie: CookieOptions = {
        path: "/",
        secure: true,
        httpOnly: true,
        sameSite: "lax",
    };
    reply
        .header("x-request-id", "request-42")
        .appendHeader("link", "</users?page=2>; rel=next")
        .setCookie("session", "token", cookie)
        .type("application/json; charset=utf-8")
        .status(HttpStatus.Ok)
        .send({ id: 1 });
}
```

Los nombres y valores de headers se validan en el límite nativo. Los headers que controlan el framing del mensaje (`connection`, `content-length` y `transfer-encoding`) y `set-cookie` no se pueden cambiar mediante la API genérica de headers. Use `setCookie(name, value, options?)` y `clearCookie` para cookies. Las opciones de cookie pueden definir `domain`, `path`, `maxAge`, `secure`, `httpOnly` y `sameSite`; `sameSite: "none"` requiere `secure: true`. JSON es el tipo de contenido predeterminado cuando no se llama a `type(...)`.

## Caché condicional

Defina un `etag` entre comillas con `header(...)` en una respuesta cacheable de `GET` o `HEAD`. Cuando `If-None-Match` contiene la misma etiqueta, incluida su forma débil o una etiqueta en una lista separada por comas, Tyrus devuelve `304 Not Modified`, conserva el ETag y omite el cuerpo. Los ETags no válidos o sin comillas nunca producen una respuesta condicional.

Use una fecha HTTP válida en `last-modified` cuando la representación tenga un instante de modificación significativo. En ausencia de `If-None-Match`, `If-Modified-Since` igual o posterior a ese instante también produce `304 Not Modified`. `If-None-Match` siempre tiene precedencia.

## Compresión de respuesta

Tyrus negocia `gzip` automáticamente para respuestas almacenadas en búfer, comprimibles y de al menos 1024 bytes cuando la solicitud lo acepta. Una respuesta comprimida incluye `Content-Encoding: gzip` y `Vary: Accept-Encoding`. Nunca recomprime un `Content-Encoding` explícito, formatos ya comprimidos ni una respuesta con ETag fuerte, porque un validador fuerte identifica una representación exacta. Brotli y la compresión por streaming se planifican por separado.

```tyrus
reply.header("etag", "\"users-v1\"").status(HttpStatus.Ok).send({
    id: 1,
});
```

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
