---
title: tyrus:http
description: Native HTTP APIs for tyrus services and generated API projects.
---

# tyrus:http

`tyrus:http` is the native HTTP surface for server and route handling. It is designed for API projects generated with `tyrus new --target api` and explicit services that need typed request and response helpers.

## Imports

```tyrus
import { CookieOptions, CorsOptions, createRouter, HttpCacheOptions, HttpError, HttpReply, HttpReplyOptions, HttpRequest, HttpResponse, HttpRouter, HttpServer, HttpStatus, ServerOptions } from "tyrus:http";
```

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Creates a native HTTP router. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Named HTTP status codes. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | Typed reply API for controllers. |
| `HttpRouter` | `type HttpRouter` | Native router returned by `createRouter`. |
| `HttpRequest` | `interface HttpRequest` | Raw request available to pre-handlers and raw routes. |
| [`HttpResponse`](./http-response.md) | `interface HttpResponse` | Raw response used by pre-handlers and raw routes. |
| `HttpCacheOptions` | `interface HttpCacheOptions` | ETag configuration passed through `HttpReplyOptions`. |
| `HttpReplyOptions` | `interface HttpReplyOptions` | Optional response metadata passed as the second `reply.send` argument. |
| [`CorsOptions`](./cors-options.md) | `interface CorsOptions` | Complete configuration passed to `app.cors(...)`. |
| [`CookieOptions`](./cookie-options.md) | `interface CookieOptions` | Optional attributes passed to `reply.setCookie(...)`. |
| `ServerOptions` | `interface ServerOptions` | Host, request timeout and concurrency limit passed to `app.listen(...)`. |
| `HttpError` | `interface HttpError` | Recoverable failure thrown by `app.listen(...)`, with a stable `code` and a readable `message`. |
| `HttpServer` | `type HttpServer` | Running server returned by `app.start(...)`, with `port()`, `close()` and `closed()`. |

## Quick Start

A minimal REST API with typed responses and validation:

```tyrus
import { createRouter, HttpError, HttpReply, HttpRouter, HttpStatus } from "tyrus:http";

interface TodoItem {
    id: i64;
    title: string;
    done: boolean;
}

interface TodoListResponse {
    items: TodoItem[];
    total: i32;
}

interface CreateTodoInput {
    @minLength(1)
    title: string;
}

const app: HttpRouter = createRouter();
let nextId: i64 = 1;
const todos: TodoItem[] = [];

app.get("/todos", {
    response: { 200: TodoListResponse },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({
            items: todos,
            total: todos.length as i32,
        });
    },
});

app.post("/todos", {
    response: { 201: TodoItem },
    handler: (request, reply) => {
        const input: CreateTodoInput = request.body;
        const todo: TodoItem = { id: nextId, title: input.title, done: false };
        nextId += 1;
        todos.push(todo);
        reply.status(HttpStatus.Created).send(todo);
    },
});

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```

::: warning Keep layers separated
API lint rules expect routes to declare routing, controllers to translate HTTP boundaries, services to contain business behavior, and repositories to own direct database access.
:::
