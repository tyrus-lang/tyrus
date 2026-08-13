---
title: parseSocketAddress
description: Faz parsing de um endereço de socket IPv4 ou IPv6 sem realizar I/O.
---

# parseSocketAddress

`parseSocketAddress` faz parsing de um endereço e porta, incluindo a notação IPv6 entre colchetes.

A função valida toda a entrada sem abrir um socket. Texto inválido produz um opcional ausente.

<SignatureBlock>parseSocketAddress(value: string): SocketAddress?</SignatureBlock>

```tyrus
import { SocketAddress, parseSocketAddress } from "tyrus:net";

const address: SocketAddress? = parseSocketAddress("[2001:db8::10]:443");
if (address) {
    console.log(address.port); // 443
}
```

## Tratamento de erro

::: danger error
```tyrus
import { parseSocketAddress } from "tyrus:net";

const address = parseSocketAddress("127.0.0.1:99999");
console.log(address ?? "missing"); // "missing"
```
:::

Portas inválidas e endereços malformados produzem o resultado opcional ausente; esta função não lança `NetError`.
