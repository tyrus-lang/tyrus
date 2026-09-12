---
title: HttpClientStreamResponse
description: HTTP client response whose body is read progressively.
---

# HttpClientStreamResponse

`HttpClientStreamResponse` is the response returned by `await fetch.stream(url, options?)`. It resolves after the status and headers arrive, while its body remains in the connection until it is read.

<SignatureBlock>HttpClientStreamResponse</SignatureBlock>

## Methods

| Method | Signature | Purpose |
| --- | --- | --- |
| `status` | `() => i32` | Returns the HTTP status code. |
| `ok` | `() => boolean` | Returns whether the status is in the `2xx` range. |
| `header` | `(name: string) => string?` | Returns a response header without regard to its case. |
| `stream` | `() => Promise<ReadableStream<u8[]>>` | Returns the progressively readable body. |
| `close` | `() => void` | Aborts an unread body and releases the response. |

## Usage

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

Use ordinary `fetch(...)` when the full body is needed as `text()`, `bytes()`, or `json<T>()`. `fetch.stream(...)` keeps at most a bounded transfer buffer in memory and applies backpressure while `ReadableStream.read()` is waiting. Once `stream()` returns its reader, `close()` releases the response head without interrupting that reader; close the reader to abandon the transfer. Closing a response before obtaining a reader cancels its transfer. A transport failure before the headers arrive rejects `fetch.stream(...)` with `HttpError`; a failure after that point fails the readable stream with `StreamError`.
