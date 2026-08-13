---
title: tyrus:net
description: Native address, name resolution, and asynchronous TCP APIs.
---

# tyrus:net

`tyrus:net` provides validated address parsing, system name resolution, and asynchronous TCP networking for native programs.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, tcpConnect, tcpListen, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Address parsing and resolution

| Item | Signature | Purpose |
|------|-----------|---------|
| `parseIpAddress` | `(value: string) => IpAddress?` | Parses an IPv4 or IPv6 address without performing I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Parses an address with a port, including bracketed IPv6 notation. |
| `resolve` | `(host: string) => Promise<string[]> throws NetError` | Resolves a host through the system resolver. |
| `reverseLookup` | `(address: string) => Promise<string> throws NetError` | Performs reverse name lookup for an address. |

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

## Example

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
