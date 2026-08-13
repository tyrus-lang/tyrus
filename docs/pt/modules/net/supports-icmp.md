---
title: supportsIcmp
description: Detecta se sondagens de rede ICMP estão disponíveis.
---

# supportsIcmp

`supportsIcmp` informa se o ambiente atual permite os sockets necessários para `ping` e `traceroute`.

No Linux, o resultado verifica as duas capacidades de sondagem. Em plataformas não suportadas ou sandboxes restritas, retorna `false`.

<SignatureBlock>supportsIcmp(): boolean</SignatureBlock>

```tyrus
import { supportsIcmp } from "tyrus:net";

if (supportsIcmp()) {
    console.log("network probes available"); // "network probes available"
}
```

## Tratamento de erro

::: danger error
```tyrus
import { ping, supportsIcmp } from "tyrus:net";

async function probe(): Promise<void> {
    if (!supportsIcmp()) {
        console.log("ERR_NET_UNSUPPORTED"); // "ERR_NET_UNSUPPORTED"
        return;
    }
    await ping("127.0.0.1");
}
```
:::

A verificação de capacidade não lança erros. As sondagens rejeitam com `ERR_NET_UNSUPPORTED` quando ela retorna `false`.
