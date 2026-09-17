---
title: createRouter
description: Create an HTTP router through tyrus:http.
---

# createRouter

`createRouter` creates a native HTTP router. Routes are declared with a route object: `response` maps each status code to the interface that describes its payload, and `handler` receives `(request, reply)`. Every status a handler sends must be declared in `response`, so `reply.status(...).send(...)` is validated against the schema.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>



<!-- @include: ../../.fragments/modules/http/create-router/createrouter.md -->
## Route Patterns

The router supports standard HTTP methods and path parameters:

<!-- @include: ../../.fragments/modules/http/create-router/route-patterns.md -->

## Error Handling

Use `HttpError` constructors to return typed error responses:

<!-- @include: ../../.fragments/modules/http/create-router/error-handling.md -->
