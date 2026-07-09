---
title: rsts:http
description: Native HTTP APIs for rsts services and generated API projects.
---

# rsts:http

`rsts:http` is the native HTTP surface for server and route handling. It is designed for API projects generated with `rsts new --target api` and for explicit services that need typed request and response helpers.

## Imports

```typescript
import { HttpStatus, serve } from "rsts:http";
```

## Status Codes

Prefer `HttpStatus` members over raw numeric codes. The linter rule `http-no-raw-status-code` warns when a response uses an integer directly.

```typescript
import { HttpStatus } from "rsts:http";

export function health(reply: HttpReply): void {
    reply.status(HttpStatus.Ok).send({ ok: true });
}
```

## Replies

Controllers should complete every success path with the official reply API.

```typescript
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ id: 1 });
}
```

`controller-must-send-response` validates this at lint time for API-targeted projects.

## API Layers

Generated API projects follow route, controller, service, and repository layers. Route files declare HTTP routing, controllers translate HTTP boundaries, services contain business behavior, and repositories own direct database access.

```typescript
// routes/users.rsts
router.post("/users", createUserController);

// controllers/users.rsts
export function createUserController(reply: HttpReply): void {
    reply.status(HttpStatus.Created).send({ ok: true });
}
```

The API lint rules keep the layers separated: controllers should not access the database directly, services should not depend on `HttpReply`, and repositories should not throw HTTP-layer errors.

## Errors

Runtime and validation failures should go through runtime helpers and write diagnostics to stderr. Normal response bodies remain part of the HTTP response, not terminal stdout.
