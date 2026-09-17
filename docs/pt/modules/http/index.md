---
title: tyrus:http
description: APIs HTTP nativas para services tyrus e projetos API gerados.
---

# tyrus:http

`tyrus:http` é a superfície HTTP nativa para servidor e rotas. Ele foi pensado para projetos API gerados com `tyrus new --target api` e services explícitos que precisam de helpers tipados de request e response.

## Imports

<SignatureBlock>import { createRouter, HttpError, HttpReply, HttpStatus } from "tyrus:http";</SignatureBlock>

## Itens exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`createRouter`](./create-router.md) | `() => HttpRouter` | Cria um router HTTP nativo. |
| [`HttpStatus`](./http-status.md) | `enum HttpStatus` | Códigos HTTP nomeados. |
| [`HttpReply`](./http-reply.md) | `type HttpReply<T>` | API de reply tipada para controllers. |
| [`HttpError`](./http-error.md) | `HttpError.*(...)` | Construtores tipados de erro HTTP. |

## Início rápido

Uma REST API mínima com respostas tipadas e validação:

<!-- @include: ../../../.fragments/modules/http/index/quick-start.md -->

::: warning Mantenha camadas separadas
Regras de lint de API esperam que routes declarem roteamento, controllers traduzam fronteiras HTTP, services contenham comportamento de negócio e repositories concentrem acesso direto ao banco.
:::
