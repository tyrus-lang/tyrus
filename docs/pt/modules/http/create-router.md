---
title: createRouter
description: Crie um router HTTP por tyrus:http.
---

# createRouter

`createRouter` cria um router HTTP nativo. Rotas são declaradas com um objeto de rota: `response` mapeia cada status code para a interface que descreve seu payload, e `handler` recebe `(request, reply)`. Todo status que um handler envia precisa estar declarado em `response`, então `reply.status(...).send(...)` é validado contra o schema. Schemas de resposta aceitam campos escalares e arrays de escalares, inclusive campos opcionais; um campo ausente é omitido do objeto JSON. Schemas de requisição aceitam campos escalares obrigatórios e arrays de escalares, continuam estritos e rejeitam propriedades que não são declaradas pelo schema de cada parte da requisição.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## HttpRouter

`HttpRouter` é o valor nativo de router retornado por `createRouter()`. Ele registra rotas e expõe as funções de método HTTP (`get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query` e `trace`), `fallback`, `cors` e `listen`. Uma requisição `HEAD` preserva o status e os headers da resposta, mas nunca transfere um corpo.



```tyrus
import { CorsOptions, createRouter, HttpRouter, HttpStatus } from "tyrus:http";

interface HealthResponse {
    ok: boolean;
}

const app: HttpRouter = createRouter();
const cors: CorsOptions = {
    origin: ["https://example.com"],
    methods: ["GET"],
    allowedHeaders: [],
    exposedHeaders: [],
    credentials: false,
    maxAge: 0,
};

app.cors(cors);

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
## Padrões de rota

O router suporta métodos HTTP padrão e parâmetros de path:

```tyrus
import { createRouter, HttpRouter, HttpStatus } from "tyrus:http";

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

interface ApiError {
    message: string;
}

const app: HttpRouter = createRouter();

// GET with path parameter
app.get("/users/:id", {
    response: { 200: UserResponse, 404: ApiError },
    handler: (request, reply) => {
        const userId: i64 = request.params.id;
        const user: UserResponse = { id: userId, name: "Ada" };
        reply.status(HttpStatus.Ok).send(user);
    },
});

// POST with validated body
app.post("/users", {
    response: { 201: UserResponse, 422: ApiError },
    handler: (request, reply) => {
        const input: CreateUserInput = request.body;
        const created: UserResponse = { id: 1, name: input.name };
        reply.status(HttpStatus.Created).send(created);
    },
});

// DELETE with no content
app.delete("/users/:id", {
    response: { 204: void },
    handler: (request, reply) => {
        reply.status(HttpStatus.NoContent).send();
    },
});

app.listen(3000);
```

## Pré-handlers

As opções de rota podem incluir `preHandler`, um array literal de funções síncronas nomeadas. Importe `HttpRequest` e `HttpResponse` ao declarar um pre-handler. Ele recebe o `HttpRequest` bruto e retorna `HttpResponse | true`: `true` continua para o próximo pre-handler ou controller, enquanto um `HttpResponse` interrompe a cadeia e é enviado imediatamente. A cadeia é fixa em tempo de compilação e está disponível tanto nas rotas quanto em `fallback`.

## Tratamento de erros

Declare o corpo de erro na aplicação e mapeie um erro de domínio na fronteira do controller para o status HTTP escolhido. O status HTTP já está disponível ao cliente como status da resposta e não precisa ser duplicado no JSON.

```tyrus
import { createRouter, HttpRouter, HttpStatus } from "tyrus:http";

interface ApiError {
    message: string;
}

const app: HttpRouter = createRouter();

app.get("/items/:id", {
    response: { 404: ApiError },
    handler: (request, reply) => {
        const itemId: i64 = request.params.id;

        if (itemId > 100) {
            reply.status(HttpStatus.NotFound).send({ message: "Item not found" });
            return;
        }
    },
});

app.listen(3000);
```
