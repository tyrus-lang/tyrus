---
title: tcpListen
description: Bind an asynchronous TCP listener.
---

# tcpListen

`tcpListen` binds a TCP endpoint and returns a `TcpListener` handle.

Use `accept` to receive connections. The optional timeout applies to the bind operation and is expressed in milliseconds.

<SignatureBlock>tcpListen(address: string, timeoutMs?: u64): Promise&lt;TcpListener&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function listen(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    listener.close();
}
```

## Error Handling

::: danger error
```tyrus
import { NetError, tcpListen } from "tyrus:net";

async function listen(): Promise<void> throws NetError {
    try {
        await tcpListen("127.0.0.1:99999", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
:::

Binding failures reject with `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, or another dedicated `ERR_NET_*` code.
