---
title: tcpConnect
description: Open an asynchronous TCP connection.
---

# tcpConnect

`tcpConnect` connects to a TCP endpoint and returns a `TcpStream` handle.

The optional timeout is expressed in milliseconds. The returned stream supports asynchronous reads, writes, shutdown, and close.

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```

## Error Handling

::: danger error
```tyrus
import { NetError, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    try {
        await tcpConnect("127.0.0.1:1", 100);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_CONNECTION_REFUSED"
    }
}
```
:::

Connection failures reject with `ERR_NET_TIMEOUT`, `ERR_NET_CONNECTION_REFUSED`, or another dedicated `ERR_NET_*` code.
