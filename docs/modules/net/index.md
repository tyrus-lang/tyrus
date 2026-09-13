---
title: tyrus:net
description: Native address, name resolution, asynchronous TCP and UDP APIs, and capability-gated network probes.
---

# tyrus:net

`tyrus:net` provides validated address parsing, system name resolution, asynchronous TCP and UDP networking, and capability-gated network probes for native programs.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, UdpPacket, UdpSocket, tcpConnect, tcpListen, udpBind, ping, traceroute, supportsIcmp, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Address parsing and resolution

| Item | Signature | Purpose |
|------|-----------|---------|
| [`parseIpAddress`](./parse-ip-address.md) | `(value: string) => IpAddress?` | Parses an IPv4 or IPv6 address without performing I/O. |
| [`parseSocketAddress`](./parse-socket-address.md) | `(value: string) => SocketAddress?` | Parses an address with a port, including bracketed IPv6 notation. |
| [`resolve`](./resolve.md) | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resolves a host through the system resolver. |
| [`reverseLookup`](./reverse-lookup.md) | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Performs reverse name lookup for an address. |

Invalid address text returns an absent optional from the parsing functions. Resolution failures reject with `NetError`, whose stable `code` identifies the failure and whose `message` is human-readable.

## Contract and support

Network handles are explicit imported types. Methods borrow their handle, so a socket remains usable until `close()`; closing it interrupts pending I/O and later operations reject with `ERR_NET_CLOSED`. TCP and UDP operations may run concurrently, with each socket operation serialized by the handle. `NetworkInterface` remains provided by `tyrus:os` to avoid a duplicate network-interface type.

| Code | Meaning |
|------|---------|
| `ERR_NET_INVALID_ADDRESS` | The address text is invalid. |
| `ERR_NET_TIMEOUT` | The operation exceeded its timeout. |
| `ERR_NET_PERMISSION` | The operating system or sandbox denied the operation. |
| `ERR_NET_CLOSED` | The socket was closed. |
| `ERR_NET_UNSUPPORTED` | The current platform has no implementation for the operation. |

The initial support matrix is Linux for address parsing, resolution, TCP, UDP, ping, and traceroute; macOS and Windows support address parsing, resolution, TCP, and UDP, while ICMP probes reject with `ERR_NET_UNSUPPORTED` until their native backends are available.

## TCP

`tcpConnect(address, timeoutMs?)` returns `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` returns `Promise<TcpListener>`. The optional timeout is expressed in milliseconds.

| Item | Signature | Purpose |
|------|-----------|---------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Reads up to the requested number of bytes; EOF is an empty array. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Writes bytes and returns the number written, which may be smaller than the input length. |
| `TcpStream.shutdown` | `() => Promise<void>` | Shuts down the stream's write side. |
| `TcpStream.localAddress` | `() => string` | Returns the local socket address. |
| `TcpStream.peerAddress` | `() => string` | Returns the remote socket address. |
| `TcpStream.stream` | `() => Promise<DuplexStream<u8[], u8[]>>` | Hands the connection to a bounded byte duplex. |
| `TcpStream.close` | `() => void` | Closes the stream and wakes pending I/O. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Accepts the next connection. |
| `TcpListener.localAddress` | `() => string` | Returns the listening socket address. |
| `TcpListener.close` | `() => void` | Closes the listener and wakes a pending accept. |

Closing a stream or listener makes later operations reject with `ERR_NET_CLOSED` and interrupts pending reads or accepts without blocking the executor. A timeout rejects with `ERR_NET_TIMEOUT`; other failures use a dedicated `ERR_NET_*` code. `stream()` hands the connection to a `DuplexStream<u8[], u8[]>` whose sides apply backpressure; closing its writable side shuts down only the write direction, so the peer reads end-of-file while this side can still read the answer. From then on the duplex owns the socket, and the stream's own `read`, `write` and `shutdown` reject with `ERR_NET_STREAMED`.

## UDP

`udpBind(address)` returns `Promise<UdpSocket>`. `sendTo` sends one datagram and returns the number of bytes sent. `receiveFrom` returns the received bytes and the sender address; a datagram larger than `maxBytes` is truncated to that limit. The maximum datagram payload is 65,507 bytes.

| Item | Signature | Purpose |
|------|-----------|---------|
| `UdpSocket.sendTo` | `(data: u8[], address: string, timeoutMs?: u64) => Promise<u64>` | Sends one datagram to the destination address. |
| `UdpSocket.receiveFrom` | `(maxBytes: u32, timeoutMs?: u64) => Promise<UdpPacket>` | Receives one datagram, truncating it to `maxBytes`. |
| `UdpSocket.setBroadcast` | `(enabled: boolean) => Promise<void> throws NetError` | Enables or disables broadcast transmission. |
| `UdpSocket.setTtl` | `(ttl: u32) => Promise<void> throws NetError` | Sets the IP time-to-live value. |
| `UdpSocket.localAddress` | `() => string` | Returns the bound socket address. |
| `UdpSocket.close` | `() => void` | Closes the socket and wakes a pending receive. |
| `UdpPacket.data` | `u8[]` | Contains the datagram payload. |
| `UdpPacket.address` | `string` | Contains the sender socket address. |

Closing a UDP socket makes later operations reject with `ERR_NET_CLOSED`. A timeout rejects with `ERR_NET_TIMEOUT`; malformed input, bind failures, allocation failures, option failures, and receive failures use dedicated `ERR_NET_*` codes. TTL accepts values from 1 through 255 and rejects other values with `ERR_NET_INVALID_TTL`. Broadcast and TTL changes reject with `ERR_NET_PERMISSION` when denied by the operating system and `ERR_NET_OPTION` for other platform errors.

## Network probes

On Linux, `supportsIcmp()` reports whether the current execution environment permits both ICMP ping and traceroute sockets. `ping` sends one ICMP Echo request; `traceroute` sends UDP probes with increasing TTL values and reports responding IPv4 hops, using `"*"` for a hop that does not respond before the timeout. Other platforms currently return `false` and reject probes with `ERR_NET_UNSUPPORTED`; probes never replace ICMP with a TCP connection.

| Item | Signature | Purpose |
|------|-----------|---------|
| [`supportsIcmp`](./supports-icmp.md) | `() => boolean` | Reports whether ICMP probes are available. |
| [`ping`](./ping.md) | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Measures one ICMP probe and returns its round-trip time in milliseconds when supported. |
| [`traceroute`](./traceroute.md) | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Reports up to 30 IPv4 hops when supported. |

## Example

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    listener.close();
}
```
