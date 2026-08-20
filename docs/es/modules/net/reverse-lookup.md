---
title: reverseLookup
description: Resuelve una dirección textual de vuelta a un nombre de host.
---

# reverseLookup

`reverseLookup` realiza una resolución inversa de nombre para una dirección.

La resolución es asíncrona y acepta un timeout opcional en milisegundos. Los fallos rechazan con un `NetError` estructurado.

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name); // "localhost"
}
```

## Manejo de errores

::: danger error
```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    try {
        await reverseLookup("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
:::

Los fallos habituales incluyen `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE` y `ERR_NET_TIMEOUT`.
