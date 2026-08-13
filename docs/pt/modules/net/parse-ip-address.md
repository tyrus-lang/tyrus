---
title: parseIpAddress
description: Faz parsing de um endereço IPv4 ou IPv6 sem realizar I/O.
---

# parseIpAddress

`parseIpAddress` faz parsing de um endereço textual IPv4 ou IPv6 e retorna `IpAddress?`.

A função valida toda a entrada sem acessar a rede. Texto inválido produz um opcional ausente.

<SignatureBlock>parseIpAddress(value: string): IpAddress?</SignatureBlock>

```tyrus
import { IpAddress, parseIpAddress } from "tyrus:net";

const address: IpAddress? = parseIpAddress("192.0.2.10");
if (address) {
    console.log(address.family); // "IPv4"
}
```

## Tratamento de erro

::: danger error
```tyrus
import { parseIpAddress } from "tyrus:net";

const address = parseIpAddress("not-an-ip");
console.log(address ?? "missing"); // "missing"
```
:::

Uma entrada inválida é representada pelo resultado opcional ausente; esta função não lança `NetError`.
