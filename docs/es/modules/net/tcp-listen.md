---
title: tcpListen
description: Vincula un listener TCP asíncrono.
---

# tcpListen

## Nombre

`tcpListen` vincula un endpoint TCP y devuelve un handle `TcpListener`.

## Descripción

Usa `accept` para recibir conexiones. El timeout opcional se aplica al bind y se expresa en milisegundos.

## Firma

<SignatureBlock>tcpListen(address: string, timeoutMs?: u64): Promise&lt;TcpListener> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function listen(): Promise&lt;void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```

## Ejemplo de error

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

Los fallos de bind rechazan con `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` u otro código `ERR_NET_*` dedicado.
