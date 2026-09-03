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

## Headers e cookies

Prepare os metadados da resposta antes de `status(...).send(...)`. `header(name, value)` substitui um header, `appendHeader(name, value)` adiciona outro valor, `removeHeader(name)` remove valores definidos antes no reply e `type(value)` define `Content-Type`.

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

Nomes e valores de headers são validados na fronteira nativa. Headers que controlam o framing da mensagem (`connection`, `content-length` e `transfer-encoding`) e `set-cookie` não podem ser alterados pela API genérica de headers. Use `setCookie(name, value, options?)` e `clearCookie` para cookies. As opções de cookie podem definir `domain`, `path`, `maxAge`, `secure`, `httpOnly` e `sameSite`; `sameSite: "none"` exige `secure: true`. JSON é o tipo de conteúdo padrão quando `type(...)` não é chamado.

## Cache condicional

Defina um `etag` entre aspas com `header(...)` em uma resposta cacheável de `GET` ou `HEAD`. Quando `If-None-Match` contém a mesma tag, incluindo sua forma fraca ou uma tag em uma lista separada por vírgulas, o Tyrus retorna `304 Not Modified`, preserva o ETag e omite o corpo. ETags inválidos ou sem aspas nunca produzem uma resposta condicional.

Use uma data HTTP válida em `last-modified` quando a representação tiver um instante de modificação significativo. Na ausência de `If-None-Match`, `If-Modified-Since` igual ou posterior a esse instante também produz `304 Not Modified`. `If-None-Match` sempre tem precedência.

## Compressão de resposta

O Tyrus negocia `gzip` automaticamente para respostas bufferizadas, compressíveis e com pelo menos 1024 bytes quando a requisição o aceita. Uma resposta comprimida inclui `Content-Encoding: gzip` e `Vary: Accept-Encoding`. Ele nunca recomprime um `Content-Encoding` explícito, formatos já compactados ou uma resposta com ETag forte, pois um validador forte identifica uma representação exata. Brotli e compressão por streaming são planejados separadamente.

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

`controller-must-send-response` valida que caminhos de sucesso do controller enviem uma resposta.
