---
title: tcpListen
description: Vincula um listener TCP assíncrono.
---

# tcpListen

`tcpListen` vincula um endpoint TCP e retorna um handle `TcpListener`.

Use `accept` para receber conexões. O timeout opcional se aplica ao bind e é expresso em milissegundos.

<SignatureBlock>tcpListen(address: string, timeoutMs?: u64): Promise&lt;TcpListener&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function listen(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    listener.close();
}
```

## Tratamento de erro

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

Falhas de bind rejeitam com `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` ou outro código `ERR_NET_*` dedicado.
