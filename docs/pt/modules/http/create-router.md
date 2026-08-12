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

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## Padrões de rota

O router suporta métodos HTTP padrão e parâmetros de path:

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

## Tratamento de erros

Use construtores `HttpError` para retornar respostas de erro tipadas:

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
