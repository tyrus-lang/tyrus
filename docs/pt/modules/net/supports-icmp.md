---
title: supportsIcmp
description: Detecta se sondagens de rede ICMP estão disponíveis.
---

# supportsIcmp

## Nome

`supportsIcmp` informa se o ambiente atual permite os sockets necessários para `ping` e `traceroute`.

## Descrição

No Linux, o resultado verifica as duas capacidades de sondagem. Em plataformas não suportadas ou sandboxes restritas, retorna `false`.

## Assinatura

<SignatureBlock>supportsIcmp(): boolean</SignatureBlock>

## Exemplo de código

```tyrus
import { supportsIcmp } from "tyrus:net";

if (supportsIcmp()) {
    console.log("network probes available");
}
```

## Exemplo de erro

```tyrus
import { ping, supportsIcmp } from "tyrus:net";

async function probe(): Promise&lt;void> {
    if (!supportsIcmp()) {
        console.log("ERR_NET_UNSUPPORTED");
        return;
    }
    await ping("127.0.0.1");
}
```

A verificação de capacidade não lança erros. As sondagens rejeitam com `ERR_NET_UNSUPPORTED` quando ela retorna `false`.
