---
title: tyrus:http
description: Native HTTP APIs for tyrus services and generated API projects.
---

# tyrus:http

`tyrus:http` is the native HTTP surface for server and route handling. It is designed for API projects generated with `tyrus new --target api` and explicit services that need typed request and response helpers.

## Imports

<SignatureBlock>import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";</SignatureBlock>

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Creates a native HTTP router. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Named HTTP status codes. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | Typed reply API for controllers. |
| [`HttpError`](./http-error.md) | `HttpError.*(...)` | Typed HTTP error constructors. |

## Quick Start

A minimal REST API with typed responses and validation:

<!-- @include: ../../.fragments/modules/http/index/quick-start.md -->

::: warning Keep layers separated
API lint rules expect routes to declare routing, controllers to translate HTTP boundaries, services to contain business behavior, and repositories to own direct database access.
:::
