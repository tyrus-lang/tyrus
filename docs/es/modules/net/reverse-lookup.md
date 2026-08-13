---
title: reverseLookup
description: Resuelve una dirección textual de vuelta a un nombre de host.
---

# reverseLookup

## Nombre

`reverseLookup` realiza una resolución inversa de nombre para una dirección.

## Descripción

La resolución es asíncrona y acepta un timeout opcional en milisegundos. Los fallos rechazan con un `NetError` estructurado.

## Firma

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name);
}
```

## Ejemplo de error

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    try {
        await reverseLookup("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Los fallos habituales incluyen `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE` y `ERR_NET_TIMEOUT`.
