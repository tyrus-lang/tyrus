---
title: udpBind
description: Vincula um socket UDP assíncrono.
---

# udpBind

`udpBind` vincula um socket UDP local e retorna um handle `UdpSocket` explícito.

O socket retornado pode enviar e receber datagramas de forma assíncrona. O handle deve ser fechado quando não for mais necessário.

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress()); // "127.0.0.1:random-port"
    socket.close();
}
```

## Tratamento de erro

::: danger error
```tyrus
import { NetError, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    try {
        await udpBind("127.0.0.1:99999");
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
:::

Falhas de bind rejeitam com `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` ou outro código `ERR_NET_*` dedicado.
