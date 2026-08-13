---
title: tyrus:net
description: APIs nativas de direcciones, resolución de nombres, TCP y UDP asíncronos y sondeos de red condicionados por capacidad.
---

# tyrus:net

`tyrus:net` proporciona parsing validado de direcciones, resolución de nombres del sistema, comunicación TCP y UDP asíncrona y sondeos de red condicionados por capacidad para programas nativos.

## Imports

<SignatureBlock>import { NetError, TcpListener, TcpStream, UdpPacket, UdpSocket, tcpConnect, tcpListen, udpBind, ping, traceroute, supportsIcmp, parseIpAddress, parseSocketAddress, resolve, reverseLookup } from "tyrus:net";</SignatureBlock>

## Parsing y resolución de direcciones

| Elemento | Firma | Finalidad |
|----------|-------|-----------|
| `parseIpAddress` | `(value: string) => IpAddress?` | Analiza una dirección IPv4 o IPv6 sin realizar I/O. |
| `parseSocketAddress` | `(value: string) => SocketAddress?` | Analiza una dirección con puerto, incluida la notación IPv6 entre corchetes. |
| `resolve` | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resuelve un host mediante el resolvedor del sistema. |
| `reverseLookup` | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Realiza una búsqueda inversa de nombre para una dirección. |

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

## UDP

`udpBind(address)` devuelve `Promise<UdpSocket>`. `sendTo` envía un datagrama y devuelve la cantidad de bytes enviados. `receiveFrom` devuelve los bytes recibidos y la dirección del remitente; un datagrama mayor que `maxBytes` se trunca a ese límite. El payload máximo de un datagrama es de 65.507 bytes.

| Elemento | Firma | Finalidad |
|------|------------|---------|
| `UdpSocket.sendTo` | `(data: u8[], address: string, timeoutMs?: u64) => Promise<u64>` | Envía un datagrama a la dirección de destino. |
| `UdpSocket.receiveFrom` | `(maxBytes: u32, timeoutMs?: u64) => Promise<UdpPacket>` | Recibe un datagrama y lo trunca a `maxBytes`. |
| `UdpSocket.setBroadcast` | `(enabled: boolean) => Promise<void> throws NetError` | Activa o desactiva el envío por broadcast. |
| `UdpSocket.setTtl` | `(ttl: u32) => Promise<void> throws NetError` | Establece el valor de time-to-live de IP. |
| `UdpSocket.localAddress` | `() => string` | Devuelve la dirección local del socket. |
| `UdpSocket.close` | `() => void` | Cierra el socket y despierta un receive pendiente. |
| `UdpPacket.data` | `u8[]` | Contiene el payload del datagrama. |
| `UdpPacket.address` | `string` | Contiene la dirección del socket remitente. |

Cerrar un socket UDP hace que las operaciones posteriores rechacen con `ERR_NET_CLOSED`. Un tiempo de espera rechaza con `ERR_NET_TIMEOUT`; las entradas inválidas y los fallos de bind, asignación, opciones o recepción usan códigos `ERR_NET_*` dedicados. TTL acepta valores de 1 a 255 y rechaza los demás con `ERR_NET_INVALID_TTL`. Los cambios de broadcast y TTL rechazan con `ERR_NET_PERMISSION` cuando el sistema operativo deniega la operación y con `ERR_NET_OPTION` para otros fallos de la plataforma.

## Sondeos de red

`supportsIcmp()` informa si el backend ICMP está permitido por la plataforma y el entorno de ejecución actuales. `ping` y `traceroute` rechazan con `ERR_NET_UNSUPPORTED` cuando devuelve `false`; nunca sustituyen ICMP por una conexión TCP.

| Elemento | Firma | Finalidad |
|------|------------|---------|
| `supportsIcmp` | `() => boolean` | Informa si los sondeos ICMP están disponibles. |
| `ping` | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Mide un sondeo ICMP y devuelve el tiempo de ida y vuelta en milisegundos cuando hay soporte. |
| `traceroute` | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Informa los saltos que responden cuando hay soporte. |

## Ejemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress());
    listener.close();
}
```
