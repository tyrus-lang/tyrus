---
title: tcpConnect
description: Abre uma conexão TCP assíncrona.
---

# tcpConnect

## Nome

`tcpConnect` conecta a um endpoint TCP e retorna um handle `TcpStream`.

## Descrição

O timeout opcional é expresso em milissegundos. O stream retornado oferece leitura, escrita, shutdown e close assíncronos.

## Assinatura

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise&lt;void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```

## Exemplo de erro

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

Falhas de conexão rejeitam com `ERR_NET_TIMEOUT`, `ERR_NET_REFUSED` ou outro código `ERR_NET_*` dedicado.
