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
| `parseIpAddress` | `(value: string) => IpAddress?` | Parses an IPv4 or IPv6 address without performing I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Parses an address with a port, including bracketed IPv6 notation. |
| `resolve` | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resolves a host through the system resolver. |
| `reverseLookup` | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Performs reverse name lookup for an address. |

Invalid address text returns an absent optional from the parsing functions. Resolution failures reject with `NetError`, whose stable `code` identifies the failure and whose `message` is human-readable.

## TCP

`tcpConnect(address, timeoutMs?)` returns `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` returns `Promise<TcpListener>`. The optional timeout is expressed in milliseconds.

| Item | Signature | Purpose |
|------|-----------|---------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Reads up to the requested number of bytes; EOF is an empty array. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Writes bytes and returns the number written, which may be smaller than the input length. |
| `TcpStream.shutdown` | `() => Promise<void>` | Shuts down the stream's write side. |
| `TcpStream.localAddress` | `() => string` | Returns the local socket address. |
| `TcpStream.peerAddress` | `() => string` | Returns the remote socket address. |
| `TcpStream.close` | `() => void` | Closes the stream and wakes pending I/O. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Accepts the next connection. |
| `TcpListener.localAddress` | `() => string` | Returns the listening socket address. |
| `TcpListener.close` | `() => void` | Closes the listener and wakes a pending accept. |

Closing a stream or listener makes later operations reject with `ERR_NET_CLOSED` and interrupts pending reads or accepts without blocking the executor. A timeout rejects with `ERR_NET_TIMEOUT`; other failures use a dedicated `ERR_NET_*` code.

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

`supportsIcmp()` reports whether the current platform and execution environment permit the ICMP backend. `ping` and `traceroute` reject with `ERR_NET_UNSUPPORTED` when it returns `false`; they never replace ICMP with a TCP connection.

| Item | Signature | Purpose |
|------|-----------|---------|
| `supportsIcmp` | `() => boolean` | Reports whether ICMP probes are available. |
| `ping` | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Measures one ICMP probe and returns its round-trip time in milliseconds when supported. |
| `traceroute` | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Reports responding hops when supported. |

## Example

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
