---
title: listen
description: Start an HTTP server and handle startup errors.
---

# listen

`app.listen(port, options?)` binds the router to a port and blocks until the server stops. If startup fails, it throws `HttpError`, which you can catch to report or handle the failure.

<SignatureBlock>app.listen(port: i32, options?: ServerOptions): void</SignatureBlock>

## Print the bound port

Code after `app.listen(...)` runs only after the server stops. Use `app.start(...)` when startup code needs to print the port while the server is running. It returns an `HttpServer` after a successful bind, so `server.port()` reports the actual port, including when the requested port was `0`.

<!-- @include: ../../.fragments/modules/http/listen-example.md -->

`app.start(port, options?)` accepts the same options and reports startup failures through `HttpError`. `server.closed()` keeps the async entry point alive until the server shuts down.

## Options

Pass a `ServerOptions` object as the second argument to `listen` or `start`. See [ServerOptions](./server-options.md) for the available settings.
