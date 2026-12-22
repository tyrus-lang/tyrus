---
title: HttpError
description: El valor de error que devuelven las operaciones de red de tyrus:http.
---

# HttpError

`HttpError` es el error de toda operación de `tyrus:http` que puede fallar: iniciar un servidor, hacer una petición con `fetch` y conversar por un WebSocket. Estas operaciones devuelven un `Result`, así que el fallo es un valor que el programa lee con `match`, propaga con `?` o trata con `onfail`.

## Campos

| Campo | Tipo | Significado |
|-------|------|---------|
| `code` | `string` | Identificador estable, como `ERR_HTTP_FETCH_TIMEOUT`. Es el que se compara. |
| `message` | `string` | Descripción para personas. El texto puede cambiar entre versiones. |

`HttpError` es una interfaz, así que un archivo que cita su nombre o lee sus campos la importa por nombre.

## De dónde viene

| Operación | Códigos |
|-----------|-------|
| `app.listen(...)` | `ERR_HTTP_LISTEN`, `ERR_HTTP_TLS`, `ERR_HTTP_ROUTE_CONFLICT` |
| `fetch(...)`, `fetch.get(...)` y los otros verbos, `fetch.stream(...)` | `ERR_HTTP_FETCH_*` |
| `connectWebSocket(...)` y los métodos de `WebSocket` | `ERR_HTTP_WS_*` |

La [página del servidor](./listen.md) y la [página de WebSocket](./websocket.md) listan los códigos de cada operación.

## Tratar un fallo

<!-- @include: ../../../.fragments/modules/http/http-error/handling.md -->

Una respuesta con estado `404` o `500` no es un `HttpError`: el servidor respondió, y `response.ok()` dice si respondió con éxito. `HttpError` significa que no hubo una respuesta utilizable.

## Responder con un error

Un handler no construye un `HttpError`. Declara la forma de cada respuesta de error en `response` y envía ese valor con el estado correspondiente.

<!-- @include: ../../../.fragments/modules/http/http-error/answering.md -->
