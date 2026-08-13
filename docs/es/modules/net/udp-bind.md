---
title: udpBind
description: Vincula un socket UDP asíncrono.
---

# udpBind

`udpBind` vincula un socket UDP local y devuelve un handle `UdpSocket` explícito.

El socket devuelto puede enviar y recibir datagramas de forma asíncrona. El handle debe cerrarse cuando ya no sea necesario.

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress()); // "127.0.0.1:random-port"
    socket.close();
}
```

## Manejo de errores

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

Los fallos de bind rechazan con `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` u otro código `ERR_NET_*` dedicado.
