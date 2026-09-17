---
title: tcpListen
description: Vincula um listener TCP assíncrono.
---

# tcpListen

`tcpListen` vincula um endpoint TCP e retorna um handle `TcpListener`.

Use `accept` para receber conexões. O timeout opcional se aplica ao bind e é expresso em milissegundos.

<SignatureBlock>tcpListen(address: string, timeoutMs?: u64): Promise&lt;TcpListener&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/tcp-listen/tcplisten.md -->

## Tratamento de erro

::: danger error
<!-- @include: ../../../.fragments/modules/net/tcp-listen/error-handling.md -->
:::

Falhas de bind rejeitam com `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` ou outro código `ERR_NET_*` dedicado.
