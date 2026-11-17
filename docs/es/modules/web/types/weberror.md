---
title: Tipo WebError
description: Código estable y mensaje legible de fallos del runtime web.
---

# WebError

`WebError` representa un fallo del runtime del navegador, incluido el montaje en el DOM, el despacho de señales y las solicitudes HTTP JSON realizadas con `fetchJson` o `postJson`.

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `code` | `string` | Identificador estable del error (ej: `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Explicación legible del fallo. |

Los helpers de búsqueda JSON devuelven estos errores dentro de `Result`, no como rechazos de Promise. Los códigos estables de solicitud incluyen `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE` y `ERR_WEB_POST_JSON`.



<!-- @include: ../../../../.fragments/modules/web/types/weberror.md -->
