---
title: Tipo WebError
description: Código estable y mensaje legible de fallos del runtime web.
---

# WebError

`WebError` representa un fallo del runtime del navegador, incluido el montaje en el DOM, el despacho de señales, las solicitudes HTTP, las operaciones del portapapeles y las consultas de permisos de las API web.

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `code` | `string` | Identificador estable del error (ej: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicación legible del fallo. |

Los helpers de solicitudes devuelven estos errores dentro de `Result`, no como rechazos de Promise. Los códigos estables incluyen `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` y `ERR_WEB_POST_JSON`.

Los helpers del portapapeles devuelven errores dentro de `Result` con códigos estables para capacidades no compatibles, contextos inseguros, permisos denegados, operaciones canceladas, selectores no válidos, elementos ausentes y fallos de operación.

`loadWasm` devuelve fallos de carga dentro de `Result` con códigos estables, incluidos `ERR_WEB_WASM_INVALID_URL`, `ERR_WEB_WASM_UNSUPPORTED`, `ERR_WEB_WASM_HTTP_ERROR`, `ERR_WEB_WASM_ABORTED`, `ERR_WEB_WASM_FETCH_FAILED` y `ERR_WEB_WASM_INSTANTIATION_FAILED`.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
