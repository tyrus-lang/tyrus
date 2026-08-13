---
title: tcpConnect
description: Abre una conexión TCP asíncrona.
---

# tcpConnect

## Nombre

`tcpConnect` conecta con un endpoint TCP y devuelve un handle `TcpStream`.

## Descripción

El timeout opcional se expresa en milisegundos. El stream devuelto ofrece lectura, escritura, shutdown y close asíncronos.

## Firma

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise&lt;void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```

## Ejemplo de error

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

Los fallos de conexión rechazan con `ERR_NET_TIMEOUT`, `ERR_NET_REFUSED` u otro código `ERR_NET_*` dedicado.
