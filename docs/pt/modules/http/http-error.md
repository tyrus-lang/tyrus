---
title: HttpError
description: O valor de erro devolvido pelas operações de rede de tyrus:http.
---

# HttpError

`HttpError` é o erro de toda operação de `tyrus:http` que pode falhar: iniciar um servidor, fazer uma requisição com `fetch` e conversar por um WebSocket. Essas operações retornam um `Result`, então a falha é um valor que o programa lê com `match`, repassa com `?` ou trata com `onfail`.

## Campos

| Campo | Tipo | Significado |
|-------|------|---------|
| `code` | `string` | Identificador estável, como `ERR_HTTP_FETCH_TIMEOUT`. É este que se compara. |
| `message` | `string` | Descrição para pessoas. O texto pode mudar entre versões. |

`HttpError` é uma interface, então um arquivo que cita o nome ou lê seus campos a importa pelo nome.

## De onde ele vem

| Operação | Códigos |
|-----------|-------|
| `app.listen(...)` | `ERR_HTTP_LISTEN`, `ERR_HTTP_TLS`, `ERR_HTTP_ROUTE_CONFLICT` |
| `fetch(...)`, `fetch.get(...)` e os outros verbos, `fetch.stream(...)` | `ERR_HTTP_FETCH_*` |
| `connectWebSocket(...)` e os métodos de `WebSocket` | `ERR_HTTP_WS_*` |

A [página do servidor](./listen.md) e a [página de WebSocket](./websocket.md) listam os códigos de cada operação.

## Tratando uma falha

<!-- @include: ../../../.fragments/modules/http/http-error/handling.md -->

Uma resposta com status `404` ou `500` não é um `HttpError`: o servidor respondeu, e `response.ok()` diz se a resposta foi de sucesso. `HttpError` significa que não houve resposta utilizável.

## Respondendo com um erro

Um handler não constrói um `HttpError`. Ele declara o formato de cada resposta de erro em `response` e envia esse valor com o status correspondente.

<!-- @include: ../../../.fragments/modules/http/http-error/answering.md -->
