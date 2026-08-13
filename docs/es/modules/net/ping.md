---
title: ping
description: Mide un viaje de ida y vuelta ICMP Echo.
---

# ping

## Nombre

`ping` envía una solicitud ICMP Echo y devuelve el tiempo de ida y vuelta en milisegundos.

## Descripción

La función está disponible cuando `supportsIcmp()` devuelve true. Está implementada en Linux y rechaza de forma recuperable cuando la plataforma o el sandbox no ofrecen la capacidad necesaria.

## Firma

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64> throws NetError</SignatureBlock>

## Ejemplo de código

```tyrus
import { NetError, ping, supportsIcmp } from "tyrus:net";

async function measure(): Promise&lt;void> throws NetError {
    if (supportsIcmp()) {
        const milliseconds: u64 = await ping("127.0.0.1", 1000);
        console.log(milliseconds);
    }
}
```

## Ejemplo de error

```tyrus
import { NetError, ping } from "tyrus:net";

async function measure(): Promise&lt;void> throws NetError {
    try {
        await ping("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code);
    }
}
```

Los fallos usan `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` o `ERR_NET_UNSUPPORTED`.
