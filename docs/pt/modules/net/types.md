---
title: tipos de tyrus:net
description: Tipos de handle, pacote, endereço e erro exportados por tyrus:net.
---

# Tipos de tyrus:net

## Nome

`tyrus:net` exporta tipos explícitos de handle, valores estruturados de endereço, pacotes de datagrama e `NetError`.

## Descrição

Os handles são importados por nome e devem ser fechados quando não forem mais necessários. `NetError` expõe um `code` estável e uma `message` legível.

## Assinatura

<SignatureBlock>UdpSocket | TcpStream | TcpListener | UdpPacket | IpAddress | SocketAddress | NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { IpAddress, NetError, TcpStream, UdpPacket } from "tyrus:net";

function inspect(address: IpAddress, stream: TcpStream, packet: UdpPacket): void throws NetError {
    console.log(address.family, stream.peerAddress(), packet.address);
}
```

## Exemplo de erro

```tyrus
import { NetError } from "tyrus:net";

function report(error: NetError): void {
    console.log(error.code, error.message);
}
```

`ERR_NET_CLOSED`, `ERR_NET_TIMEOUT` e outros códigos `ERR_NET_*` identificam falhas recuperáveis sem exigir parsing da mensagem.
