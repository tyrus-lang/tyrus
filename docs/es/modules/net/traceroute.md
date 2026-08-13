---
title: traceroute
description: Traza saltos IPv4 con sondas UDP y respuestas ICMP.
---

# traceroute

## Nombre

`traceroute` informa los saltos IPv4 que responden usando sondas UDP con TTL creciente.

## Descripción

El resultado contiene como máximo 30 saltos. Un salto que no responde antes del timeout se representa con `"*"`. La función está disponible cuando `supportsIcmp()` devuelve true.

## Firma

<SignatureBlock>traceroute(address: string, timeoutMs?: u64): Promise&lt;string[]> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, supportsIcmp, traceroute } from "tyrus:net";

async function trace(): Promise&lt;void> throws NetError {
    if (supportsIcmp()) {
        const hops: string[] = await traceroute("127.0.0.1", 1000);
        console.log(hops.length);
    }
}
```

## Ejemplo de error

```tyrus
import { NetError, traceroute } from "tyrus:net";

async function trace(): Promise&lt;void> throws NetError {
    try {
        await traceroute("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Los fallos usan `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` o `ERR_NET_UNSUPPORTED`.
