---
title: createRouter
description: Create an HTTP router through tyrus:http.
---

# createRouter

`createRouter` creates a native HTTP router. Routes are declared with a route object: `response` maps each status code to the interface that describes its payload, and `handler` receives `(request, reply)`. Every status a handler sends must be declared in `response`, so `reply.status(...).send(...)` is validated against the schema. Response schemas accept scalar fields and arrays of scalars, including optional fields; an absent field is omitted from the JSON object. Request schemas accept required scalar fields and arrays of scalars, remain strict, and reject properties that are not declared by each request part's schema.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## HttpRouter

`HttpRouter` is the native router value returned by `createRouter()`. It owns route registration and exposes the HTTP method functions (`get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query`, and `trace`), `fallback`, `cors`, and `listen`. A `HEAD` request preserves the response status and headers but never transfers a body.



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
## Route Patterns

The router supports standard HTTP methods and path parameters:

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

## Pre-handlers

Route options may include `preHandler`, an array literal of named synchronous functions. Import `HttpRequest` and `HttpResponse` when declaring a pre-handler. It receives the raw `HttpRequest` and returns `HttpResponse | true`: `true` continues to the next pre-handler or controller, while an `HttpResponse` stops the chain and is sent immediately. The chain is fixed at compile time and is available on both routes and `fallback`.

## Error Handling

Declare the error body in the application, then map a domain error at the controller boundary to the selected HTTP status. The HTTP status is available to clients as the response status; it does not need to be duplicated in JSON.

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
