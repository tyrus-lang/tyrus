---
title: traceroute
description: Rastreia saltos IPv4 com sondagens UDP e respostas ICMP.
---

# traceroute

`traceroute` informa saltos IPv4 que respondem usando sondagens UDP com TTL crescente.

O resultado contém no máximo 30 saltos. Um salto que não responde até o timeout é representado por `"*"`. A função está disponível quando `supportsIcmp()` retorna true.

<SignatureBlock>traceroute(address: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/traceroute/traceroute.md -->

## Tratamento de erro

::: danger error
<!-- @include: ../../../.fragments/modules/net/traceroute/error-handling.md -->
:::

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
