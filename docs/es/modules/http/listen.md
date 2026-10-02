---
title: listen
description: Inicia un servidor HTTP y gestiona errores de inicio.
---

# listen

`app.listen(port, options?)` asocia el router a un puerto y bloquea hasta que el servidor se detiene. Si el inicio falla, lanza `HttpError`, que puede capturar para informar o gestionar el fallo.

<SignatureBlock>app.listen(port: i32, options?: ServerOptions): void</SignatureBlock>

## Imprimir el puerto asociado

El código después de `app.listen(...)` solo se ejecuta cuando el servidor se detiene. Use `app.start(...)` cuando el código de inicio necesite imprimir el puerto mientras el servidor está en ejecución. Devuelve un `HttpServer` después de asociar el puerto correctamente, por lo que `server.port()` informa del puerto real, incluso si el puerto solicitado era `0`.

<!-- @include: ../../../.fragments/modules/http/listen-example.md -->

`app.start(port, options?)` acepta las mismas opciones e informa de los fallos de inicio mediante `HttpError`. `server.closed()` mantiene activa la función de entrada asíncrona hasta que el servidor se cierra.

## Opciones

Pase un objeto `ServerOptions` como segundo argumento de `listen` o `start`. Consulte [ServerOptions](./server-options.md) para ver las opciones disponibles.
