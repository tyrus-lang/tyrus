---
title: udpBind
description: Bind an asynchronous UDP socket.
---

# udpBind

## Name

`udpBind` binds a local UDP socket and returns an explicit `UdpSocket` handle.

## Description

The returned socket can send and receive datagrams asynchronously. The handle must be closed when it is no longer needed.

## Signature

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket> throws NetError</SignatureBlock>

## Code example

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function openSocket(): Promise&lt;void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    console.log(socket.localAddress());
    socket.close();
}
```

## Error example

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

Binding failures reject with `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, or another dedicated `ERR_NET_*` code.
