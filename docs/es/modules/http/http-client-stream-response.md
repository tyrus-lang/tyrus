---
title: HttpClientStreamResponse
description: Respuesta del cliente HTTP cuyo cuerpo se lee progresivamente.
---

# HttpClientStreamResponse

`HttpClientStreamResponse` es la respuesta devuelta por `await fetch.stream(url, options?)`. Se resuelve después de que llegan el estado y las cabeceras, mientras que su cuerpo permanece en la conexión hasta que se lee.

<SignatureBlock>HttpClientStreamResponse</SignatureBlock>

## Métodos

| Método | Firma | Propósito |
| --- | --- | --- |
| `status` | `() => i32` | Devuelve el código de estado HTTP. |
| `ok` | `() => boolean` | Devuelve si el estado está en el rango `2xx`. |
| `header` | `(name: string) => string?` | Devuelve una cabecera de respuesta sin considerar mayúsculas y minúsculas. |
| `stream` | `() => Promise<ReadableStream<u8[]>>` | Devuelve el cuerpo legible progresivamente. |
| `close` | `() => void` | Cancela un cuerpo no leído y libera la respuesta. |

## Uso

```tyrus
import { fetch, HttpClientStreamResponse, HttpError } from "tyrus:http";
import { ReadableStream, StreamError } from "tyrus:stream";

async function openDownload(url: string): Promise<ReadableStream<u8[]>> {
    try {
        const response: HttpClientStreamResponse = await fetch.stream(url);
        const body: ReadableStream<u8[]> = await response.stream();
        response.close();
        return body;
    } catch (error: HttpError) {
        console.error(error.code);
        throw error;
    }
}

async function download(url: string): Promise<void> {
    const body: ReadableStream<u8[]> = await openDownload(url);

    try {
        const first: u8[]? = await body.read();
    } catch (error: StreamError) {
        console.error(error.code);
    }
}
```

Usa `fetch(...)` normal cuando se necesite el cuerpo completo como `text()`, `bytes()` o `json<T>()`. `fetch.stream(...)` conserva como máximo un búfer de transferencia limitado en memoria y aplica backpressure mientras `ReadableStream.read()` está esperando. Después de que `stream()` devuelve su lector, `close()` libera la cabecera de la respuesta sin interrumpir ese lector; cierra el lector para abandonar la transferencia. Cerrar una respuesta antes de obtener un lector cancela su transferencia. Un fallo de transporte antes de que lleguen las cabeceras rechaza `fetch.stream(...)` con `HttpError`; un fallo después de ese punto hace que el stream legible falle con `StreamError`.
