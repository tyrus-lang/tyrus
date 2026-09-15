---
title: tyrus:net types
description: Handle, packet, address, and error types exported by tyrus:net.
---

# tyrus:net types

`tyrus:net` exports structured address and packet values, structured recoverable errors, and explicit TCP and UDP handles.

::: tip Types must be imported by name
`IpAddress`, `SocketAddress`, `UdpPacket`, `UdpSocket`, `TcpStream`, `TcpListener`, and `NetError` must be imported explicitly whenever their fields or methods are used.
:::

## IpAddress

`IpAddress` is returned by [`parseIpAddress()`](./parse-ip-address.md). It represents one validated IPv4 or IPv6 address.

| Field | Type | Description |
|-------|------|-------------|
| `address` | `string` | Canonical textual address, such as `"192.0.2.10"` or `"2001:db8::10"`. |
| `family` | `string` | Address family: `"IPv4"` or `"IPv6"`. |

```tyrus
import { IpAddress, parseIpAddress } from "tyrus:net";

const address: IpAddress? = parseIpAddress("192.0.2.10");
if (address) {
    console.log(address.address, address.family); // "192.0.2.10", "IPv4"
}
```

## SocketAddress

`SocketAddress` is returned by [`parseSocketAddress()`](./parse-socket-address.md). It combines a validated IP address with its port.

| Field | Type | Description |
|-------|------|-------------|
| `ip` | `IpAddress` | The parsed IPv4 or IPv6 address. |
| `port` | `u16` | Port number from `0` through `65535`. |

```tyrus
import { SocketAddress, parseSocketAddress } from "tyrus:net";

const endpoint: SocketAddress? = parseSocketAddress("[2001:db8::10]:443");
if (endpoint) {
    console.log(endpoint.ip.address, endpoint.ip.family, endpoint.port); // "2001:db8::10", "IPv6", 443
}
```

## UdpPacket

`UdpPacket` is returned by [`UdpSocket.receiveFrom()`](#udpsocket-methods). It contains one received datagram and its sender address.

| Field | Type | Description |
|-------|------|-------------|
| `data` | `u8[]` | Datagram payload, truncated to the `maxBytes` requested by `receiveFrom`. |
| `address` | `string` | Sender socket address, such as `"127.0.0.1:50000"`. |

```tyrus
import { NetError, UdpPacket, UdpSocket, udpBind } from "tyrus:net";

async function receive(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    const packet: UdpPacket = await socket.receiveFrom(1024, 1000);
    console.log(packet.data.length, packet.address); // 5, "127.0.0.1:50000"
    socket.close();
}
```

## NetError

`NetError` is the recoverable error type for asynchronous network operations.

`NetError` is an `Error`: a `catch (error)` without an annotation receives it, and `error is NetError` narrows the binding to it, with every field of `NetError`.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable machine-readable code, such as `"ERR_NET_TIMEOUT"`. |
| `message` | `string` | Human-readable explanation of the failure. |

```tyrus
import { NetError, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    try {
        await tcpConnect("127.0.0.1:1", 100);
    } catch (error: NetError) {
        console.log(error.code, error.message); // "ERR_NET_CONNECTION_REFUSED", "the TCP connection was refused"
    }
}
```

## UdpSocket methods

`UdpSocket` is returned by [`udpBind()`](./udp-bind.md). Close it after its final operation; later calls reject with `ERR_NET_CLOSED`.

| Method | Signature | Description |
|--------|-----------|-------------|
| `sendTo` | `(data: u8[], address: string, timeoutMs?: u64) => Promise<u64>` | Sends one datagram and returns the number of bytes sent. |
| `receiveFrom` | `(maxBytes: u32, timeoutMs?: u64) => Promise<UdpPacket>` | Receives one datagram and its sender address. |
| `setBroadcast` | `(enabled: boolean) => Promise<void>` | Enables or disables broadcast transmission. |
| `setTtl` | `(ttl: u32) => Promise<void>` | Sets IP TTL; valid values are `1` through `255`. |
| `localAddress` | `() => string` | Returns the bound local address. |
| `close` | `() => void` | Closes the socket and interrupts pending receives. |

```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function useUdp(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    await socket.setBroadcast(false);
    await socket.setTtl(64);
    const sent: u64 = await socket.sendTo([104, 101, 108, 108, 111], "127.0.0.1:9000", 1000);
    console.log(socket.localAddress(), sent); // "127.0.0.1:random-port", 5
    socket.close();
}
```

## TcpStream methods

`TcpStream` is returned by [`tcpConnect()`](./tcp-connect.md) and [`TcpListener.accept()`](#tcplistener-methods). Close it after its final operation.

| Method | Signature | Description |
|--------|-----------|-------------|
| `read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Reads up to `maxBytes`; EOF is an empty array. |
| `write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Writes bytes and returns the number written. |
| `shutdown` | `() => Promise<void>` | Closes the write side while retaining the read side. |
| `localAddress` | `() => string` | Returns the local socket address. |
| `peerAddress` | `() => string` | Returns the remote socket address. |
| `stream` | `() => Promise<DuplexStream<u8[], u8[]>>` | Hands the connection to a bounded byte duplex; closing its writable side shuts down only the write direction. Afterwards `read`, `write` and `shutdown` reject with `ERR_NET_STREAMED`. |
| `close` | `() => void` | Closes the stream and interrupts pending I/O. |

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function useTcp(): Promise<void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    const written: u64 = await stream.write([104, 105], 1000);
    const data: u8[] = await stream.read(1024, 1000);
    await stream.shutdown();
    console.log(stream.localAddress(), stream.peerAddress(), written, data.length); // "127.0.0.1:random-port", "127.0.0.1:8080", 2, 2
    stream.close();
}
```

## TcpListener methods

`TcpListener` is returned by [`tcpListen()`](./tcp-listen.md). Close it after it stops accepting connections.

| Method | Signature | Description |
|--------|-----------|-------------|
| `accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Accepts the next connection. |
| `localAddress` | `() => string` | Returns the bound listening address. |
| `close` | `() => void` | Closes the listener and interrupts pending accepts. |

```tyrus
import { NetError, TcpListener, TcpStream, tcpListen } from "tyrus:net";

async function acceptOne(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    const stream: TcpStream = await listener.accept(1000);
    console.log(stream.peerAddress()); // "127.0.0.1:random-port"
    stream.close();
    listener.close();
}
```

## Error handling

::: danger error
```tyrus
import { NetError, UdpSocket, udpBind } from "tyrus:net";

async function useClosedSocket(): Promise<void> throws NetError {
    const socket: UdpSocket = await udpBind("127.0.0.1:0");
    socket.close();
    try {
        await socket.receiveFrom(32, 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_CLOSED"
    }
}
```
:::
