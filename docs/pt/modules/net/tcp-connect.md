---
title: tcpConnect
description: Abre uma conexão TCP assíncrona.
---

# tcpConnect

`tcpConnect` conecta a um endpoint TCP e retorna um handle `TcpStream`.

O timeout opcional é expresso em milissegundos. O stream retornado oferece leitura, escrita, shutdown e close assíncronos.

<SignatureBlock>tcpConnect(address: string, timeoutMs?: u64): Promise&lt;TcpStream&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, TcpStream, tcpConnect } from "tyrus:net";

async function connect(): Promise<void> throws NetError {
    const stream: TcpStream = await tcpConnect("127.0.0.1:8080", 1000);
    stream.close();
}
```

## Tratamento de erro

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

Falhas de conexão rejeitam com `ERR_NET_TIMEOUT`, `ERR_NET_CONNECTION_REFUSED` ou outro código `ERR_NET_*` dedicado.
