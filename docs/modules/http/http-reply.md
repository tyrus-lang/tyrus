---
title: HttpReply
description: Typed HTTP reply API for tyrus controllers.
---

# HttpReply

`HttpReply<T>` is the typed response object used by HTTP controllers.

Controllers may return `void` or `Promise<void>`. Async inline controllers infer `Promise<void>` when the return annotation is omitted, and the HTTP runtime waits for settlement before finalizing the response. The single-send and complete-success-path checks include code on both sides of `await`.

## Usage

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
Error response schemas belong to the application. A service should return domain data or throw a domain error; a controller or future error boundary maps it to an HTTP status and this declared response body.

## Headers and cookies

Prepare response metadata before `status(...).send(...)`. `header(name, value)` replaces a header, `appendHeader(name, value)` adds another value, `removeHeader(name)` removes values set earlier in the reply, and `type(value)` sets `Content-Type`.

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

Header names and values are validated at the native boundary. Headers that control message framing (`connection`, `content-length`, and `transfer-encoding`) and `set-cookie` cannot be changed through the generic header API. Use `setCookie(name, value, options?)` and `clearCookie` for cookies. Cookie options can set `domain`, `path`, `maxAge`, `secure`, `httpOnly`, and `sameSite`; `sameSite: "none"` requires `secure: true`. JSON is the default content type when `type(...)` is not called.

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

`controller-must-send-response` validates that controller success paths send a response.
