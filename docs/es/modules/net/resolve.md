---
title: resolve
description: Resuelve un nombre de host mediante el resolvedor del sistema.
---

# resolve

`resolve` resuelve un nombre de host o una dirección en direcciones textuales.

La resolución es asíncrona y acepta un timeout opcional en milisegundos. Los fallos rechazan con un `NetError` estructurado.

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length); // 1
}
```

## Manejo de errores

::: danger error
```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    try {
        await resolve("invalid.invalid", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
:::

Los fallos habituales incluyen `ERR_NET_RESOLVE` y `ERR_NET_TIMEOUT`.
