---
title: Tipo WebError
description: Código estável e mensagem legível de falhas do runtime web.
---

# WebError

`WebError` representa uma falha do runtime do navegador, incluindo montagem no DOM, despacho de sinais e falhas HTTP retornadas por `fetchJson`, `postJson`, `putJson`, `patchJson`, `deleteJson` ou `fetchText`.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |

Os helpers de busca JSON retornam esses erros dentro de `Result`, não como rejeições de Promise. Os códigos estáveis de requisição incluem `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` e `ERR_WEB_POST_JSON`.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
