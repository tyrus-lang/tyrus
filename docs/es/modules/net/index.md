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
| [`parseIpAddress`](./parse-ip-address.md) | `(value: string) => IpAddress?` | Analiza una dirección IPv4 o IPv6 sin realizar I/O. |
| [`parseSocketAddress`](./parse-socket-address.md) | `(value: string) => SocketAddress?` | Analiza una dirección con puerto, incluida la notación IPv6 entre corchetes. |
| [`resolve`](./resolve.md) | `(host: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Resuelve un host mediante el resolvedor del sistema. |
| [`reverseLookup`](./reverse-lookup.md) | `(address: string, timeoutMs?: u64) => Promise<string> throws NetError` | Realiza una búsqueda inversa de nombre para una dirección. |

El texto de dirección inválido devuelve un opcional ausente en las funciones de parsing. Los fallos de resolución rechazan con `NetError`, cuyo `code` estable identifica el fallo y cuyo `message` es legible.

## Contrato y soporte

Los handles de red son tipos importados explícitos. Los métodos toman prestado el handle, por lo que el socket permanece utilizable hasta `close()`; cerrarlo interrumpe el I/O pendiente y las operaciones posteriores rechazan con `ERR_NET_CLOSED`. Las operaciones TCP y UDP pueden ejecutarse de forma concurrente, pero cada operación del socket se serializa mediante el handle. `NetworkInterface` continúa siendo proporcionada por `tyrus:os` para evitar un tipo duplicado de interfaz de red.

| Código | Significado |
|------|---------|
| `ERR_NET_INVALID_ADDRESS` | El texto de la dirección no es válido. |
| `ERR_NET_TIMEOUT` | La operación superó su timeout. |
| `ERR_NET_PERMISSION` | El sistema operativo o sandbox denegó la operación. |
| `ERR_NET_CLOSED` | El socket fue cerrado. |
| `ERR_NET_UNSUPPORTED` | La plataforma actual no tiene implementación para la operación. |

La matriz inicial de soporte es Linux para parsing de direcciones, resolución, TCP, UDP, ping y traceroute; macOS y Windows admiten parsing de direcciones, resolución, TCP y UDP, mientras que los sondeos ICMP rechazan con `ERR_NET_UNSUPPORTED` hasta que sus backends nativos estén disponibles.

## TCP

`tcpConnect(address, timeoutMs?)` devuelve `Promise<TcpStream>`. `tcpListen(address, timeoutMs?)` devuelve `Promise<TcpListener>`. El timeout opcional se expresa en milisegundos.

| Elemento | Firma | Finalidad |
|----------|-------|-----------|
| `TcpStream.read` | `(maxBytes: u32, timeoutMs?: u64) => Promise<u8[]>` | Lee hasta la cantidad solicitada de bytes; EOF es un array vacío. |
| `TcpStream.write` | `(data: u8[], timeoutMs?: u64) => Promise<u64>` | Escribe bytes y devuelve la cantidad escrita, que puede ser menor que la entrada. |
| `TcpStream.shutdown` | `() => Promise<void>` | Apaga el lado de escritura del stream. |
| `TcpStream.localAddress` | `() => string` | Devuelve la dirección local del socket. |
| `TcpStream.peerAddress` | `() => string` | Devuelve la dirección remota del socket. |
| `TcpStream.stream` | `() => Promise<DuplexStream<u8[], u8[]>>` | Entrega la conexión a un duplex de bytes acotado. |
| `TcpStream.close` | `() => void` | Cierra el stream y despierta el I/O pendiente. |
| `TcpListener.accept` | `(timeoutMs?: u64) => Promise<TcpStream>` | Acepta la siguiente conexión. |
| `TcpListener.localAddress` | `() => string` | Devuelve la dirección del socket en escucha. |
| `TcpListener.close` | `() => void` | Cierra el listener y despierta un accept pendiente. |

Cerrar un stream o listener hace que las operaciones posteriores rechacen con `ERR_NET_CLOSED` e interrumpe lecturas o accepts pendientes sin bloquear el executor. Un timeout rechaza con `ERR_NET_TIMEOUT`; los demás fallos usan un código `ERR_NET_*` dedicado. `stream()` entrega la conexión a un `DuplexStream<u8[], u8[]>` cuyos lados aplican backpressure; cerrar su lado de escritura cierra solo la dirección de escritura, así que el otro extremo lee fin de archivo mientras este lado aún puede leer la respuesta. Desde entonces el duplex es dueño del socket, y `read`, `write` y `shutdown` del propio stream rechazan con `ERR_NET_STREAMED`.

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

En Linux, `supportsIcmp()` informa si el entorno de ejecución actual permite sockets para ping y traceroute ICMP. `ping` envía una solicitud ICMP Echo; `traceroute` envía sondeos UDP con TTL creciente e informa los saltos IPv4 que responden, usando `"*"` para un salto que no responde antes del timeout. Las demás plataformas devuelven `false` y rechazan los sondeos con `ERR_NET_UNSUPPORTED`; los sondeos nunca sustituyen ICMP por una conexión TCP.

| Elemento | Firma | Finalidad |
|------|------------|---------|
| [`supportsIcmp`](./supports-icmp.md) | `() => boolean` | Informa si los sondeos ICMP están disponibles. |
| [`ping`](./ping.md) | `(address: string, timeoutMs?: u64) => Promise<u64> throws NetError` | Mide un sondeo ICMP y devuelve el tiempo de ida y vuelta en milisegundos cuando hay soporte. |
| [`traceroute`](./traceroute.md) | `(address: string, timeoutMs?: u64) => Promise<string[]> throws NetError` | Informa hasta 30 saltos IPv4 cuando hay soporte. |

## Ejemplo

```tyrus
import { NetError, TcpListener, tcpListen } from "tyrus:net";

async function openListener(): Promise<void> throws NetError {
    const listener: TcpListener = await tcpListen("127.0.0.1:0", 1000);
    console.log(listener.localAddress()); // "127.0.0.1:random-port"
    listener.close();
}
```
