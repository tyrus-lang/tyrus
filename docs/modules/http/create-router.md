---
title: createRouter
description: Create an HTTP router through tyrus:http.
---

# createRouter

`createRouter` creates a native HTTP router. Routes are declared with a route object: `response` maps each status code to the interface that describes its payload, and `handler` receives `(request, reply)`. Every status a handler sends must be declared in `response`, so `reply.status(...).send(...)` is validated against the schema.

```tyrus
import { createRouter, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

const app: HttpRouter = createRouter();

app.get("/health", {
    response: {
        200: HealthResponse
    },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({ ok: true });
    }
});

app.listen(3333);
```

## Signature

```tyrus
createRouter(): HttpRouter
```
