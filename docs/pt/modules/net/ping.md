---
title: ping
description: Mede uma ida e volta ICMP Echo.
---

# ping

## Nome

`ping` envia uma requisição ICMP Echo e retorna o tempo de ida e volta em milissegundos.

## Descrição

A função está disponível quando `supportsIcmp()` retorna true. Ela é implementada no Linux e rejeita de forma recuperável quando a plataforma ou sandbox não oferece a capacidade necessária.

## Assinatura

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, ping, supportsIcmp } from "tyrus:net";

async function measure(): Promise&lt;void> throws NetError {
    if (supportsIcmp()) {
        const milliseconds: u64 = await ping("127.0.0.1", 1000);
        console.log(milliseconds);
    }
}
```

## Exemplo de erro

```tyrus
import { NetError, ping } from "tyrus:net";

async function measure(): Promise&lt;void> throws NetError {
    try {
        await ping("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Falhas usam `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` ou `ERR_NET_UNSUPPORTED`.
