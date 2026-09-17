---
title: tcpConnect
description: Abre una conexión TCP asíncrona.
---

# tcpConnect

`tcpConnect` conecta con un endpoint TCP y devuelve un handle `TcpStream`.

El timeout opcional se expresa en milisegundos. El stream devuelto ofrece lectura, escritura, shutdown y close asíncronos.

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/tcp-connect/tcpconnect.md -->

## Manejo de errores

::: danger error
<!-- @include: ../../../.fragments/modules/net/tcp-connect/error-handling.md -->
:::

Los fallos de conexión rechazan con `ERR_NET_TIMEOUT`, `ERR_NET_CONNECTION_REFUSED` u otro código `ERR_NET_*` dedicado.
