---
title: tyrus:http
description: APIs HTTP nativas para services tyrus y proyectos API generados.
---

# tyrus:http

`tyrus:http` es la superficie HTTP nativa para servidor y rutas. Está pensado para proyectos API generados con `tyrus new --target api` y services explícitos que necesitan helpers tipados de request y response.

## Imports

```tyrus
import { CookieOptions, CorsOptions, createRouter, HttpCacheOptions, HttpError, HttpReply, HttpReplyOptions, HttpRequest, HttpResponse, HttpRouter, HttpServer, HttpStatus, ServerOptions } from "tyrus:http";
```

## Ítems exportados

| Ítem | Firma | Finalidad |
|------|-------|-----------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Crea un router HTTP nativo. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Códigos HTTP nombrados. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | API de reply tipada para controllers. |
| `HttpRouter` | `type HttpRouter` | Router nativo devuelto por `createRouter`. |
| `HttpRequest` | `interface HttpRequest` | Solicitud sin procesar disponible para pre-handlers y rutas sin procesar. |
| [`HttpResponse`](./http-response.md) | `interface HttpResponse` | Respuesta sin procesar usada por pre-handlers y rutas sin procesar. |
| `HttpCacheOptions` | `interface HttpCacheOptions` | Configuración de ETag pasada mediante `HttpReplyOptions`. |
| `HttpReplyOptions` | `interface HttpReplyOptions` | Metadatos opcionales pasados como segundo argumento de `reply.send`. |
| [`CorsOptions`](./cors-options.md) | `interface CorsOptions` | Configuración completa pasada a `app.cors(...)`. |
| [`CookieOptions`](./cookie-options.md) | `interface CookieOptions` | Atributos opcionales pasados a `reply.setCookie(...)`. |
| `ServerOptions` | `interface ServerOptions` | Host, tiempo límite de petición y límite de concurrencia pasados a `app.listen(...)`. |
| `HttpError` | `interface HttpError` | Fallo recuperable lanzado por `app.listen(...)`, con un `code` estable y un `message` legible. |
| `HttpServer` | `type HttpServer` | Servidor en ejecución devuelto por `app.start(...)`, con `port()`, `close()` y `closed()`. |

## Inicio rápido

Una API REST mínima con respuestas tipadas y validación:

```tyrus
import { createRouter, HttpError, HttpReply, HttpRouter, HttpStatus } from "tyrus:http";

interface TodoItem {
    id: i64;
    title: string;
    done: boolean;
}

interface TodoListResponse {
    items: TodoItem[];
    total: i32;
}

interface CreateTodoInput {
    @minLength(1)
    title: string;
}

const app: HttpRouter = createRouter();
let nextId: i64 = 1;
const todos: TodoItem[] = [];

app.get("/todos", {
    response: { 200: TodoListResponse },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send({
            items: todos,
            total: todos.length as i32,
        });
    },
});

app.post("/todos", {
    response: { 201: TodoItem },
    handler: (request, reply) => {
        const input: CreateTodoInput = request.body;
        const todo: TodoItem = { id: nextId, title: input.title, done: false };
        nextId += 1;
        todos.push(todo);
        reply.status(HttpStatus.Created).send(todo);
    },
});

try {
    app.listen(3000);
} catch (error: HttpError) {
    console.error(`${error.code}: ${error.message}`);
}
```

::: warning Mantén capas separadas
Las reglas de lint de API esperan que routes declaren ruteo, controllers traduzcan fronteras HTTP, services contengan comportamiento de negocio y repositories concentren acceso directo a la base de datos.
:::
