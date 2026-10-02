---
title: listen
description: Inicie um servidor HTTP e trate falhas de inicialização.
---

# listen

`app.listen(port, options?)` associa o roteador a uma porta e bloqueia até o servidor parar. Se a inicialização falhar, lança `HttpError`, que você pode capturar para informar ou tratar a falha.

<SignatureBlock>app.listen(port: i32, options?: ServerOptions): void</SignatureBlock>

## Imprimir a porta associada

O código depois de `app.listen(...)` só roda quando o servidor para. Use `app.start(...)` quando o código de inicialização precisar imprimir a porta enquanto o servidor estiver rodando. Ele retorna um `HttpServer` depois de associar a porta com sucesso, então `server.port()` informa a porta real, inclusive quando a porta solicitada foi `0`.

<!-- @include: ../../../.fragments/modules/http/listen-example.md -->

`app.start(port, options?)` aceita as mesmas opções e informa falhas de inicialização por meio de `HttpError`. `server.closed()` mantém a função de entrada assíncrona ativa até o servidor encerrar.

## Opções

Passe um objeto `ServerOptions` como segundo argumento de `listen` ou `start`. Consulte [ServerOptions](./server-options.md) para ver as configurações disponíveis.
