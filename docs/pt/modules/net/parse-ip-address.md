---
title: parseIpAddress
description: Faz parsing de um endereço IPv4 ou IPv6 sem realizar I/O.
---

# parseIpAddress

## Nome

`parseIpAddress` faz parsing de um endereço textual IPv4 ou IPv6 e retorna `IpAddress?`.

## Descrição

A função valida toda a entrada sem acessar a rede. Texto inválido produz um opcional ausente.

## Assinatura

<SignatureBlock>parseIpAddress(value: string): IpAddress?</SignatureBlock>

## Exemplo de código

```tyrus
import { IpAddress, parseIpAddress } from "tyrus:net";

const address: IpAddress? = parseIpAddress("192.0.2.10");
if (address) {
    console.log(address.family);
}
```

## Exemplo de erro

```tyrus
import { parseIpAddress } from "tyrus:net";

const address = parseIpAddress("not-an-ip");
console.log(address ?? "missing");
```

Uma entrada inválida é representada pelo resultado opcional ausente; esta função não lança `NetError`.
