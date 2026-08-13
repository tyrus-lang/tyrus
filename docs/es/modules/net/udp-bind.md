---
title: udpBind
description: Vincula un socket UDP asíncrono.
---

# udpBind

## Nombre

`udpBind` vincula un socket UDP local y devuelve un handle `UdpSocket` explícito.

## Descripción

El socket devuelto puede enviar y recibir datagramas de forma asíncrona. El handle debe cerrarse cuando ya no sea necesario.

## Firma

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise&lt;void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress());
    socket.close();
}
```

## Ejemplo de error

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

Los fallos de bind rechazan con `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` u otro código `ERR_NET_*` dedicado.
