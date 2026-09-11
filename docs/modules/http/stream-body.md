---
title: StreamBody
description: Transfer HTTP request and response bytes progressively.
---

# StreamBody

`StreamBody` declares an HTTP body transferred as `ReadableStream<u8[]>`. It is opt-in: routes without it keep their ordinary buffered `body` and responses.

<SignatureBlock>StreamBody</SignatureBlock>

## Usage

Use it on a request `body`, a response status, or both. The stream is bounded, so a slow consumer applies backpressure instead of accumulating the entire transfer in memory.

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

`StreamBody` responses use `application/octet-stream` unless `reply.type(...)` supplies another content type. They are not buffered, compressed, or assigned a synthetic `Content-Length`.

## Serving a local file

A backend can pass a file stream directly to a `StreamBody` response.

```tyrus
const source: ReadableStream<u8[]> = readFileStream("media/recording-source.bin");
reply.type("video/mp4").status(HttpStatus.Ok).send(source);
```

`media/recording-source.bin` is the local file path. `video/mp4` is the HTTP media type sent to the client; the two values are independent.

## Errors

`ReadableStream.read()`, `pipeTo()`, and `close()` can reject with `StreamError`. A failed or oversized incoming transfer fails the stream, so handle that error when the handler reads it asynchronously.

::: danger error
```tyrus
const chunk: u8[]? = await request.body.read(); // [!code error]
```
:::

Import and catch `StreamError` when reading a stream that can fail.
