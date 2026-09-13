---
title: WebSocket
description: Rutas y clientes WebSocket con mensajes completos y backpressure.
---

# WebSocket

Un WebSocket es una conexión bidireccional de larga duración. `app.ws(path, options)` convierte una ruta en una, y `connectWebSocket(url, protocols?)` abre una hacia un servidor. Los dos extremos reciben el mismo valor `WebSocket`, así que leer y escribir es igual de ambos lados.

## Opciones de la ruta

| Opción | Tipo | Finalidad |
| --- | --- | --- |
| `handler` | `(socket: WebSocket) => Promise<void>` | Obligatorio. Se ejecuta una vez por conexión; la conexión se cierra cuando su Promise termina. |
| `origins` | `string[]` | Orígenes de navegador que pueden conectarse. Sin ella solo se acepta el propio origen del servidor; una petición sin cabecera `Origin`, que no viene de una página de navegador, siempre se acepta. |
| `subprotocols` | `string[]` | Subprotocolos que habla la ruta, en orden de preferencia. |
| `maxMessageBytes` | `i64` | Mensaje más grande aceptado, 1 MB por defecto. Un mensaje mayor hace fallar el `receive` que lo lee. |

## Métodos

| Método | Firma | Finalidad |
| --- | --- | --- |
| `receive` | `() => Promise<WebSocketMessage?>` | Espera el siguiente mensaje completo; se resuelve sin mensaje cuando el otro extremo cerró la conexión. |
| `sendText` | `(text: string) => Promise<void>` | Envía un mensaje de texto y se resuelve cuando fue escrito. |
| `sendBytes` | `(data: u8[]) => Promise<void>` | Envía un mensaje binario y se resuelve cuando fue escrito. |
| `close` | `() => Promise<void>` | Envía un cierre normal y termina la conexión; cerrar dos veces no es un error. |
| `protocol` | `() => string` | El subprotocolo acordado, o una cadena vacía. |

`WebSocketMessage` lleva un mensaje completo, nunca un fragmento: `binary` indica qué campo lo contiene, `text` para un mensaje de texto y `bytes` para uno binario. Los pings se responden automáticamente y nunca llegan al programa.

Un envío espera a que la conexión acepte el mensaje, así que un emisor rápido se adapta al ritmo de un receptor lento en lugar de encolar sin límite. Solo puede haber un `receive` pendiente a la vez.

## Errores

Los fallos rechazan con `HttpError`: `ERR_HTTP_WS_CLOSED` después de `close()`, `ERR_HTTP_WS_BUSY` para un segundo `receive` pendiente, `ERR_HTTP_WS_MESSAGE_TOO_LARGE`, `ERR_HTTP_WS_RECEIVE`, `ERR_HTTP_WS_SEND`. `connectWebSocket` añade `ERR_HTTP_WS_URL`, `ERR_HTTP_WS_DNS`, `ERR_HTTP_WS_CONNECT`, `ERR_HTTP_WS_TLS`, `ERR_HTTP_WS_HANDSHAKE` y `ERR_HTTP_FETCH_BLOCKED` cuando `app.fetchPolicy(...)` rechaza el destino, que juzga igual que juzga `fetch`.

## Uso

<!-- @include: ../../../.fragments/modules/http/websocket/usage.md -->
