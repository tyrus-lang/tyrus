---
title: tyrus:http
description: APIs HTTP nativas para services tyrus e projetos API gerados.
---

# tyrus:http

`tyrus:http` é a superfície HTTP nativa para servidor e rotas. Ele foi pensado para projetos API gerados com `tyrus new --target api` e services explícitos que precisam de helpers tipados de request e response.

## Imports

```tyrus
import { CookieOptions, CorsOptions, createRouter, HttpCacheOptions, HttpError, HttpReply, HttpReplyOptions, HttpRequest, HttpResponse, HttpRouter, HttpServer, HttpStatus, ServerOptions } from "tyrus:http";
```

## Itens exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Cria um router HTTP nativo. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Códigos HTTP nomeados. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | API de reply tipada para controllers. |
| `HttpRouter` | `type HttpRouter` | Router nativo retornado por `createRouter`. |
| `HttpRequest` | `interface HttpRequest` | Requisição bruta disponível para pré-handlers e rotas brutas. |
| [`HttpResponse`](./http-response.md) | `interface HttpResponse` | Resposta bruta usada por pré-handlers e rotas brutas. |
| `HttpCacheOptions` | `interface HttpCacheOptions` | Configuração de ETag passada por `HttpReplyOptions`. |
| `HttpReplyOptions` | `interface HttpReplyOptions` | Metadados opcionais passados como o segundo argumento de `reply.send`. |
| [`CorsOptions`](./cors-options.md) | `interface CorsOptions` | Configuração completa passada para `app.cors(...)`. |
| [`CookieOptions`](./cookie-options.md) | `interface CookieOptions` | Atributos opcionais passados para `reply.setCookie(...)`. |
| `ServerOptions` | `interface ServerOptions` | Host, timeout de requisição e limite de concorrência passados para `app.listen(...)`. |
| `HttpError` | `interface HttpError` | Falha recuperável lançada por `app.listen(...)`, com um `code` estável e uma `message` legível. |
| `HttpServer` | `type HttpServer` | Servidor em execução devolvido por `app.start(...)`, com `port()`, `close()` e `closed()`. |

## Início rápido

Uma REST API mínima com respostas tipadas e validação:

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

::: warning Mantenha camadas separadas
Regras de lint de API esperam que routes declarem roteamento, controllers traduzam fronteiras HTTP, services contenham comportamento de negócio e repositories concentrem acesso direto ao banco.
:::
