---
title: traceroute
description: Rastreia saltos IPv4 com sondagens UDP e respostas ICMP.
---

# traceroute

## Nome

`traceroute` informa saltos IPv4 que respondem usando sondagens UDP com TTL crescente.

## Descrição

O resultado contém no máximo 30 saltos. Um salto que não responde até o timeout é representado por `"*"`. A função está disponível quando `supportsIcmp()` retorna true.

## Assinatura

<SignatureBlock>traceroute(address: string, timeoutMs?: u64): Promise&lt;string[]> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, supportsIcmp, traceroute } from "tyrus:net";

async function trace(): Promise&lt;void> throws NetError {
    if (supportsIcmp()) {
        const hops: string[] = await traceroute("127.0.0.1", 1000);
        console.log(hops.length);
    }
}
```

## Exemplo de erro

```tyrus
import { NetError, traceroute } from "tyrus:net";

async function trace(): Promise&lt;void> throws NetError {
    try {
        await traceroute("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
