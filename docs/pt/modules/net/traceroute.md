---
title: traceroute
description: Rastreia saltos IPv4 com sondagens UDP e respostas ICMP.
---

# traceroute

`traceroute` informa saltos IPv4 que respondem usando sondagens UDP com TTL crescente dentro de `Ok`; falhas recuperáveis da sondagem retornam como `Err(NetError)`.

O resultado contém no máximo 30 saltos. Um salto que não responde até o timeout é representado por `"*"`. A função está disponível quando `supportsIcmp()` retorna true.

<SignatureBlock label="Assinatura">traceroute(address: string, timeoutMs?: u64): Promise&lt;Result&lt;string[], NetError&gt;&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/traceroute/traceroute.md -->

## Tratamento de erro

::: danger error
<!-- @include: ../../../.fragments/modules/net/traceroute/error-handling.md -->
:::

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
