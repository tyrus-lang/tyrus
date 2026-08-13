---
title: udpBind
description: Vincula um socket UDP assíncrono.
---

# udpBind

## Nome

`udpBind` vincula um socket UDP local e retorna um handle `UdpSocket` explícito.

## Descrição

O socket retornado pode enviar e receber datagramas de forma assíncrona. O handle deve ser fechado quando não for mais necessário.

## Assinatura

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise&lt;void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress());
    socket.close();
}
```

## Exemplo de erro

```tyrus
import { NetError, udpBind } from "tyrus:net";

async function openSocket(): Promise&lt;void> throws NetError {
    try {
        await udpBind("127.0.0.1:99999");
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Falhas de bind rejeitam com `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` ou outro código `ERR_NET_*` dedicado.
