---
title: StreamBody
description: Transfiere bytes HTTP de forma progresiva.
---

# StreamBody

`StreamBody` declara un cuerpo HTTP transferido como `ReadableStream<u8[]>`. Es opt-in: las rutas sin él conservan su `body` y sus respuestas normales en búfer.

<SignatureBlock>StreamBody</SignatureBlock>

## Uso

Úsalo en un `body` de solicitud, en un estado de respuesta, o en ambos. El stream está limitado, por lo que un consumidor lento aplica backpressure en vez de acumular toda la transferencia en memoria.

```tyrus
import { createRouter, HttpRouter, HttpStatus, StreamBody } from "tyrus:http";
import { ReadableStream } from "tyrus:stream";

const app: HttpRouter = createRouter();

app.post("/relay", {
    body: StreamBody,
    response: { 200: StreamBody },
    handler: (request, reply) => {
        reply.status(HttpStatus.Ok).send(request.body);
    },
});
```

Las respuestas `StreamBody` usan `application/octet-stream` salvo que `reply.type(...)` proporcione otro tipo de contenido. No se almacenan en búfer, no se comprimen y no reciben un `Content-Length` sintético.

## Servir un archivo local

Un backend puede pasar un stream de archivo directamente a una respuesta `StreamBody`.

```tyrus
const source: ReadableStream<u8[]> = readFileStream("media/recording-source.bin");
reply.type("video/mp4").status(HttpStatus.Ok).send(source);
```

`media/recording-source.bin` es la ruta local del archivo. `video/mp4` es el tipo de medio HTTP enviado al cliente; los dos valores son independientes.

## Errores

`ReadableStream.read()`, `pipeTo()` y `close()` pueden rechazar con `StreamError`. Una transferencia entrante que falla o excede el límite hace que el stream falle, así que maneja ese error cuando el handler lo lee de forma asíncrona.

::: danger error
```tyrus
const chunk: u8[]? = await request.body.read(); // [!code error]
```
:::

Importa y captura `StreamError` al leer un stream que pueda fallar.
