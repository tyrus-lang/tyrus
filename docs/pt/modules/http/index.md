---
title: rsts:http
description: APIs HTTP nativas para services rsts e projetos API gerados.
---

# rsts:http

`rsts:http` é a superfície HTTP nativa para servidor e rotas. Ele foi pensado para projetos API gerados com `rsts new --target api` e services explícitos que precisam de helpers tipados de request e response.

## Imports

```rsts
import { createRouter, HttpError, HttpReply, HttpStatus } from "rsts:http";
```

## Itens exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Cria um router HTTP nativo. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Códigos HTTP nomeados. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | API de reply tipada para controllers. |
| [`HttpError`](./http-error.md) | `HttpError.*(...)` | Construtores tipados de erro HTTP. |

::: warning Mantenha camadas separadas
Regras de lint de API esperam que routes declarem roteamento, controllers traduzam fronteiras HTTP, services contenham comportamento de negócio e repositories concentrem acesso direto ao banco.
:::
