---
title: ping
description: Mide un viaje de ida y vuelta ICMP Echo.
---

# ping

`ping` envía una solicitud ICMP Echo y devuelve el tiempo de ida y vuelta en milisegundos.

La función está disponible cuando `supportsIcmp()` devuelve true. Está implementada en Linux y rechaza de forma recuperable cuando la plataforma o el sandbox no ofrecen la capacidad necesaria.

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/ping/ping.md -->

## Manejo de errores

::: danger error
<!-- @include: ../../../.fragments/modules/net/ping/error-handling.md -->
:::

Los fallos usan `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT` o `ERR_NET_UNSUPPORTED`.
