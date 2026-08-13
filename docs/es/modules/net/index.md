---
title: tyrus:net
description: APIs nativas de direcciones, resolución de nombres y TCP asíncrono.
---

# tyrus:net

`tyrus:net` proporciona parsing validado de direcciones, resolución de nombres del sistema y comunicación TCP asíncrona para programas nativos.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, tcpConnect, tcpListen, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Parsing y resolución de direcciones

| Elemento | Firma | Finalidad |
|----------|-------|-----------|
| `parseIpAddress` | `(value: string) => IpAddress?` | Analiza una dirección IPv4 o IPv6 sin realizar I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Analiza una dirección con puerto, incluida la notación IPv6 entre corchetes. |
| `resolve` | `(host: string) => Promise<string[]> throws NetError` | Resuelve un host mediante el resolvedor del sistema. |
| `reverseLookup` | `(address: string) => Promise<string> throws NetError` | Realiza una búsqueda inversa de nombre para una dirección. |

El texto de dirección inválido devuelve un opcional ausente en las funciones de parsing. Los fallos de resolución rechazan con `NetError`, cuyo `code` estable identifica el fallo y cuyo `message` es legible.

## TCP

`tcpConnect(address, timeoutMs?)` devuelve `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` devuelve `Promise<TcpListener>`. El timeout opcional se expresa en milisegundos.

| Elemento | Firma | Finalidad |
|----------|-------|-----------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Lee hasta la cantidad solicitada de bytes; EOF es un array vacío. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Escribe bytes y devuelve la cantidad escrita, que puede ser menor que la entrada. |
| `TcpStream.shutdown` | `() => Promise<void>` | Apaga el lado de escritura del stream. |
| `TcpStream.localAddress` | `() => string` | Devuelve la dirección local del socket. |
| `TcpStream.peerAddress` | `() => string` | Devuelve la dirección remota del socket. |
| `TcpStream.close` | `() => void` | Cierra el stream y despierta el I/O pendiente. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Acepta la siguiente conexión. |
| `TcpListener.localAddress` | `() => string` | Devuelve la dirección del socket en escucha. |
| `TcpListener.close` | `() => void` | Cierra el listener y despierta un accept pendiente. |

Cerrar un stream o listener hace que las operaciones posteriores rechacen con `ERR_NET_CLOSED` e interrumpe lecturas o accepts pendientes sin bloquear el executor. Un timeout rechaza con `ERR_NET_TIMEOUT`; los demás fallos usan un código `ERR_NET_*` dedicado.

## Ejemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
