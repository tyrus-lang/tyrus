---
title: Tipo WebError
description: Código estável e mensagem legível de falhas do runtime web.
---

# WebError

`WebError` representa uma falha do runtime do navegador, incluindo montagem no DOM, despacho de sinais, requisições HTTP, operações de clipboard e consultas de permissão feitas pelas APIs web.

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `code` | `string` | Identificador estável do erro (ex: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Descrição legível da falha. |

Os helpers de requisição retornam esses erros dentro de `Result`, não como rejeições de Promise. Os códigos estáveis incluem `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` e `ERR_WEB_POST_JSON`.

Os helpers de clipboard retornam erros dentro de `Result` com códigos estáveis para capacidades não suportadas, contextos inseguros, permissões negadas, operações canceladas, seletores inválidos, elementos ausentes e falhas da operação.

`loadWasm` retorna falhas de carregamento dentro de `Result` com códigos estáveis, incluindo `ERR_WEB_WASM_INVALID_URL`, `ERR_WEB_WASM_UNSUPPORTED`, `ERR_WEB_WASM_HTTP_ERROR`, `ERR_WEB_WASM_ABORTED`, `ERR_WEB_WASM_FETCH_FAILED` e `ERR_WEB_WASM_INSTANTIATION_FAILED`.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
