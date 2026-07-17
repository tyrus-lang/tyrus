---
title: createRouter
description: Crie um router HTTP por tyrus:http.
---

# createRouter

`createRouter` cria um router HTTP nativo. Rotas são declaradas com um objeto de rota: `response` mapeia cada status code para a interface que descreve seu payload, e `handler` recebe `(request, reply)`. Todo status que um handler envia precisa estar declarado em `response`, então `reply.status(...).send(...)` é validado contra o schema.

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

## Assinatura

```tyrus
createRouter(): HttpRouter
```
