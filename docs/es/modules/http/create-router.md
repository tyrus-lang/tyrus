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

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## Patrones de ruta

El router soporta métodos HTTP estándar y parámetros de ruta:

```tyrus
import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";

interface UserResponse {
    id: i64;
    name: string;
}

interface CreateUserInput {
    @minLength(2)
    name: string;

    @email()
    email: string;
}

const app: HttpRouter = createRouter();

// GET with path parameter
app.get("/users/:id", {
    response: { 200: UserResponse, 404: HttpError },
    handler: (request, reply) => {
        const userId: i64 = request.params.id;
        const user: UserResponse = { id: userId, name: "Ada" };
        reply.status(HttpStatus.Ok).send(user);
    },
});

// POST with validated body
app.post("/users", {
    response: { 201: UserResponse, 422: HttpError },
    handler: (request, reply) => {
        const input: CreateUserInput = request.body;
        const created: UserResponse = { id: 1, name: input.name };
        reply.status(HttpStatus.Created).send(created);
    },
});

// DELETE with no content
app.delete("/users/:id", {
    response: { 204: undefined },
    handler: (request, reply) => {
        reply.status(HttpStatus.NoContent).send();
    },
});

app.listen(3000);
```

## Manejo de errores

Usa constructores `HttpError` para retornar respuestas de error tipadas:

```tyrus
import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";

interface NotFoundResponse {
    error: string;
}

const app: HttpRouter = createRouter();

app.get("/items/:id", {
    response: { 200: NotFoundResponse, 404: NotFoundResponse },
    handler: (request, reply) => {
        const itemId: i64 = request.params.id;

        if (itemId > 100) {
            reply.status(HttpStatus.NotFound).send({ error: "Item not found" });
            return;
        }

        reply.status(HttpStatus.Ok).send({ error: "" });
    },
});
```
