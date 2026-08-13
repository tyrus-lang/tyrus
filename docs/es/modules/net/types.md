---
title: tipos de tyrus:net
description: Tipos de handle, paquete, dirección y error exportados por tyrus:net.
---

# Tipos de tyrus:net

## Nombre

`tyrus:net` exporta tipos explícitos de handle, valores estructurados de dirección, paquetes de datagrama y `NetError`.

## Descripción

Los handles se importan por nombre y deben cerrarse cuando ya no sean necesarios. `NetError` expone un `code` estable y un `message` legible.

## Firma

<SignatureBlock>UdpSocket | TcpStream | TcpListener | UdpPacket | IpAddress | SocketAddress | NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { IpAddress, NetError, TcpStream, UdpPacket } from "tyrus:net";

function inspect(address: IpAddress, stream: TcpStream, packet: UdpPacket): void throws NetError {
    console.log(address.family, stream.peerAddress(), packet.address);
}
```

## Ejemplo de error

```tyrus
import { NetError } from "tyrus:net";

function report(error: NetError): void {
    console.log(error.code, error.message);
}
```

`ERR_NET_CLOSED`, `ERR_NET_TIMEOUT` y otros códigos `ERR_NET_*` identifican fallos recuperables sin exigir analizar el mensaje.
