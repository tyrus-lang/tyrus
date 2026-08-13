---
title: traceroute
description: Rastreia saltos IPv4 com sondagens UDP e respostas ICMP.
---

# traceroute

`traceroute` informa saltos IPv4 que respondem usando sondagens UDP com TTL crescente.

O resultado contém no máximo 30 saltos. Um salto que não responde até o timeout é representado por `"*"`. A função está disponível quando `supportsIcmp()` retorna true.

<SignatureBlock>traceroute(address: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, supportsIcmp, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const hops: string[] = await traceroute("127.0.0.1", 1000);
        console.log(hops.length); // 1
    }
}
```

## Tratamento de erro

::: danger error
```tyrus
import { NetError, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    try {
        await traceroute("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
:::

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
