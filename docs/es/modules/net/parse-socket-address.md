---
title: parseSocketAddress
description: Analiza una dirección de socket IPv4 o IPv6 sin realizar I/O.
---

# parseSocketAddress

## Nombre

`parseSocketAddress` analiza una dirección y puerto, incluida la notación IPv6 entre corchetes.

## Descripción

La función valida toda la entrada sin abrir un socket. El texto inválido produce un opcional ausente.

## Firma

<SignatureBlock>parseSocketAddress(value: string): SocketAddress?</SignatureBlock>

## Ejemplo de código

```tyrus
import { SocketAddress, parseSocketAddress } from "tyrus:net";

const address: SocketAddress? = parseSocketAddress("[2001:db8::10]:443");
if (address) {
    console.log(address.port);
}
```

## Ejemplo de error

```tyrus
import { parseSocketAddress } from "tyrus:net";

const address = parseSocketAddress("127.0.0.1:99999");
console.log(address ?? "missing");
```

Los puertos inválidos y las direcciones malformadas producen el resultado opcional ausente; esta función no lanza `NetError`.
