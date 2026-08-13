---
title: tcpConnect
description: Open an asynchronous TCP connection.
---

# tcpConnect

## Name

`tcpConnect` connects to a TCP endpoint and returns a `TcpStream` handle.

## Description

The optional timeout is expressed in milliseconds. The returned stream supports asynchronous reads, writes, shutdown, and close.

## Signature

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream> throws NetError</SignatureBlock>

## Code example

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise&lt;void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```

## Error example

```tyrus
import { NetError, tcpConnect } from "tyrus:net";

async function connect(): Promise&lt;void> throws NetError {
    try {
        await tcpConnect("127.0.0.1:1", 100);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Connection failures reject with `ERR_NET_TIMEOUT`, `ERR_NET_REFUSED`, or another dedicated `ERR_NET_*` code.
