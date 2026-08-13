---
title: parseIpAddress
description: Analiza una dirección IPv4 o IPv6 sin realizar I/O.
---

# parseIpAddress

`parseIpAddress` analiza una dirección textual IPv4 o IPv6 y devuelve `IpAddress?`.

La función valida toda la entrada sin acceder a la red. El texto inválido produce un opcional ausente.

<SignatureBlock>parseIpAddress(value: string): IpAddress?</SignatureBlock>

```tyrus
import { IpAddress, parseIpAddress } from "tyrus:net";

const address: IpAddress? = parseIpAddress("192.0.2.10");
if (address) {
    console.log(address.family); // "IPv4"
}
```

## Manejo de errores

::: danger error
```tyrus
import { parseIpAddress } from "tyrus:net";

const address = parseIpAddress("not-an-ip");
console.log(address ?? "missing"); // "missing"
```
:::

La entrada inválida se representa mediante el resultado opcional ausente; esta función no lanza `NetError`.
