---
title: HttpError
description: The error value that the network operations of tyrus:http return.
---

# HttpError

`HttpError` is the error of every `tyrus:http` operation that can fail: starting a server, requesting with `fetch` and talking over a WebSocket. These operations return a `Result`, so the failure is a value the program reads with `match`, passes on with `?` or handles with `onfail`.

## Fields

| Field | Type | Meaning |
|-------|------|---------|
| `code` | `string` | Stable identifier, such as `ERR_HTTP_FETCH_TIMEOUT`. Compare this one. |
| `message` | `string` | Description for people. Its text may change between versions. |

`HttpError` is an interface, so a file that names it or reads its fields imports it by name.

## Where it comes from

| Operation | Codes |
|-----------|-------|
| `app.listen(...)` | `ERR_HTTP_LISTEN`, `ERR_HTTP_TLS`, `ERR_HTTP_ROUTE_CONFLICT` |
| `fetch(...)`, `fetch.get(...)` and the other verbs, `fetch.stream(...)` | `ERR_HTTP_FETCH_*` |
| `connectWebSocket(...)` and the methods of `WebSocket` | `ERR_HTTP_WS_*` |

The [server page](./listen.md) and the [WebSocket page](./websocket.md) list the codes of each operation.

## Handling a failure

<!-- @include: ../../.fragments/modules/http/http-error/handling.md -->

An answer with status `404` or `500` is not an `HttpError`: the server answered, and `response.ok()` tells whether it answered with success. `HttpError` means that there was no usable answer.

## Answering with an error

A handler does not build an `HttpError`. It declares the shape of each error answer in `response` and sends that value with the matching status.

<!-- @include: ../../.fragments/modules/http/http-error/answering.md -->
