---
title: tcpListen
description: Vincula um listener TCP assíncrono.
---

# tcpListen

## Nome

`tcpListen` vincula um endpoint TCP e retorna um handle `TcpListener`.

## Descrição

Use `accept` para receber conexões. O timeout opcional se aplica ao bind e é expresso em milissegundos.

## Assinatura

<SignatureBlock>tcpListen(address: string, timeoutMs?: u64): Promise&lt;TcpListener> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function listen(): Promise&lt;void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```

## Exemplo de erro

```tyrus
import { NetError, tcpListen } from "tyrus:net";

async function listen(): Promise&lt;void> throws NetError {
    try {
        await tcpListen("127.0.0.1:99999", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Falhas de bind rejeitam com `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` ou outro código `ERR_NET_*` dedicado.
