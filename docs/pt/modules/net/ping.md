---
title: ping
description: Mede uma ida e volta ICMP Echo.
---

# ping

`ping` envia uma requisição ICMP Echo e retorna o tempo de ida e volta em milissegundos.

A função está disponível quando `supportsIcmp()` retorna true. Ela é implementada no Linux e rejeita de forma recuperável quando a plataforma ou sandbox não oferece a capacidade necessária.

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/ping/ping.md -->

## Tratamento de erro

::: danger error
<!-- @include: ../../../.fragments/modules/net/ping/error-handling.md -->
:::

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
