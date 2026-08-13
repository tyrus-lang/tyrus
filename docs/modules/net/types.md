---
title: tyrus:net types
description: Handle, packet, address, and error types exported by tyrus:net.
---

# tyrus:net types

## Name

`tyrus:net` exports explicit handle types, structured address values, datagram packets, and `NetError`.

## Description

Handles are imported by name and must be closed when no longer needed. `NetError` exposes a stable `code` and a human-readable `message`.

## Signature

<SignatureBlock>UdpSocket | TcpStream | TcpListener | UdpPacket | IpAddress | SocketAddress | NetError</SignatureBlock>

## Code example

```tyrus
import { IpAddress, NetError, TcpStream, UdpPacket } from "tyrus:net";

function inspect(address: IpAddress, stream: TcpStream, packet: UdpPacket): void throws NetError {
    console.log(address.family, stream.peerAddress(), packet.address);
}
```

## Error example

```tyrus
import { NetError } from "tyrus:net";

function report(error: NetError): void {
    console.log(error.code, error.message);
}
```

`ERR_NET_CLOSED`, `ERR_NET_TIMEOUT`, and other `ERR_NET_*` codes identify recoverable network failures without requiring message parsing.
