---
title: WebSocket
description: WebSocket routes and clients with whole messages and backpressure.
---

# WebSocket

A WebSocket is a long-lived, two-way connection. `app.ws(path, options)` turns a route into one, and `connectWebSocket(url, protocols?)` opens one to a server. Both ends get the same `WebSocket` value, so reading and writing look the same on either side.

## Route options

| Option | Type | Purpose |
| --- | --- | --- |
| `handler` | `(socket: WebSocket) => Promise<void>` | Required. Runs once per connection; the connection closes when its Promise settles. |
| `origins` | `string[]` | Browser origins allowed to connect. Without it only the server's own origin is accepted; a request with no `Origin` header, which does not come from a browser page, is always accepted. |
| `subprotocols` | `string[]` | Subprotocols the route speaks, in order of preference. |
| `maxMessageBytes` | `i64` | Largest message accepted, 1 MB by default. A larger message fails the `receive` that reads it. |

## Methods

| Method | Signature | Purpose |
| --- | --- | --- |
| `receive` | `() => Promise<WebSocketMessage?>` | Waits for the next whole message; resolves with no message once the peer has closed the connection. |
| `sendText` | `(text: string) => Promise<void>` | Sends one text message and resolves once it has been written. |
| `sendBytes` | `(data: u8[]) => Promise<void>` | Sends one binary message and resolves once it has been written. |
| `close` | `() => Promise<void>` | Sends a normal close and ends the connection; closing twice is not an error. |
| `protocol` | `() => string` | The agreed subprotocol, or an empty string. |

`WebSocketMessage` carries one whole message, never a piece of one: `binary` says which field holds it, `text` for a text message and `bytes` for a binary one. Pings are answered automatically and never reach the program.

A send waits for the connection to accept the message, so a fast sender slows down to the pace of a slow peer instead of queueing without limit. Only one `receive` may be pending at a time.

## Errors

Failures reject with `HttpError`: `ERR_HTTP_WS_CLOSED` after `close()`, `ERR_HTTP_WS_BUSY` for a second pending `receive`, `ERR_HTTP_WS_MESSAGE_TOO_LARGE`, `ERR_HTTP_WS_RECEIVE`, `ERR_HTTP_WS_SEND`. `connectWebSocket` adds `ERR_HTTP_WS_URL`, `ERR_HTTP_WS_DNS`, `ERR_HTTP_WS_CONNECT`, `ERR_HTTP_WS_TLS`, `ERR_HTTP_WS_HANDSHAKE`, and `ERR_HTTP_FETCH_BLOCKED` when `app.fetchPolicy(...)` refuses the destination, which it judges the same way it judges `fetch`.

## Usage

<!-- @include: ../../.fragments/modules/http/websocket/usage.md -->
