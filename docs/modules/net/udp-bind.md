---
title: udpBind
description: Bind an asynchronous UDP socket.
---

# udpBind

`udpBind` binds a local UDP socket and returns an explicit `UdpSocket` handle.

The returned socket can send and receive datagrams asynchronously. The handle must be closed when it is no longer needed.

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress()); // "127.0.0.1:random-port"
    socket.close();
}
```

## Error Handling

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

Binding failures reject with `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, or another dedicated `ERR_NET_*` code.
