---
title: createRouter
description: Crea un router HTTP mediante tyrus:http.
---

# createRouter

`createRouter` crea un router HTTP nativo. Las rutas se declaran con un objeto de ruta: `response` mapea cada status code a la interface que describe su payload, y `handler` recibe `(request, reply)`. Todo status que un handler envía debe estar declarado en `response`, así que `reply.status(...).send(...)` se valida contra el schema.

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

## Firma

```tyrus
createRouter(): HttpRouter
```
