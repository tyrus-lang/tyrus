---
title: resolve
description: Resuelve un nombre de host mediante el resolvedor del sistema.
---

# resolve

## Nombre

`resolve` resuelve un nombre de host o una dirección en direcciones textuales.

## Descripción

La resolución es asíncrona y acepta un timeout opcional en milisegundos. Los fallos rechazan con un `NetError` estructurado.

## Firma

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length);
}
```

## Ejemplo de error

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    try {
        await resolve("invalid.invalid", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Los fallos habituales incluyen `ERR_NET_RESOLVE` y `ERR_NET_TIMEOUT`.
