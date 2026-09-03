---
title: createRouter
description: Crea un router HTTP mediante tyrus:http.
---

# createRouter

`createRouter` crea un router HTTP nativo. Las rutas se declaran con un objeto de ruta: `response` mapea cada status code a la interface que describe su payload, y `handler` recibe `(request, reply)`. Todo status que un handler envía debe estar declarado en `response`, así que `reply.status(...).send(...)` se valida contra el schema. Los schemas de respuesta pueden usar campos escalares opcionales; un campo ausente se omite del objeto JSON. Los schemas de solicitud siguen siendo estrictos en esta versión, por lo que sus campos deben ser obligatorios y cada parte de la solicitud rechaza propiedades que no están declaradas por su schema.

<SignatureBlock>createRouter(): HttpRouter</SignatureBlock>

## HttpRouter

`HttpRouter` es el valor nativo de router devuelto por `createRouter()`. Registra rutas y expone las funciones de método HTTP (`get`, `post`, `put`, `patch`, `delete`, `head`, `options`, `connect`, `query` y `trace`), `fallback`, `cors` y `listen`. Una solicitud `HEAD` conserva el estado y los headers de la respuesta, pero nunca transfiere un cuerpo.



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
## Patrones de ruta

El router soporta métodos HTTP estándar y parámetros de ruta:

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

Las opciones de ruta pueden incluir `preHandler`, un array literal de funciones síncronas nombradas. Importe `HttpRequest` y `HttpResponse` al declarar un pre-handler. Recibe el `HttpRequest` sin procesar y devuelve `HttpResponse | true`: `true` continúa al siguiente pre-handler o controller, mientras que un `HttpResponse` detiene la cadena y se envía inmediatamente. La cadena queda fija en tiempo de compilación y está disponible tanto en las rutas como en `fallback`.

## Manejo de errores

Declara el cuerpo de error en la aplicación y mapea un error de dominio en el límite del controller al status HTTP elegido. El status HTTP ya está disponible al cliente como status de la respuesta y no necesita duplicarse en JSON.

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
