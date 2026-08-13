---
title: ping
description: Mede uma ida e volta ICMP Echo.
---

# ping

`ping` envia uma requisição ICMP Echo e retorna o tempo de ida e volta em milissegundos.

A função está disponível quando `supportsIcmp()` retorna true. Ela é implementada no Linux e rejeita de forma recuperável quando a plataforma ou sandbox não oferece a capacidade necessária.

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, ping, supportsIcmp } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const milliseconds: u64 = await ping("127.0.0.1", 1000);
        console.log(milliseconds); // 0
    }
}
```

## Tratamento de erro

::: danger error
```tyrus
import { NetError, ping } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    try {
        await ping("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
:::

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
