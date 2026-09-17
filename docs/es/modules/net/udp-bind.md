---
title: udpBind
description: Vincula un socket UDP asíncrono.
---

# udpBind

`udpBind` vincula un socket UDP local y devuelve un handle `UdpSocket` explícito.

El socket devuelto puede enviar y recibir datagramas de forma asíncrona. El handle debe cerrarse cuando ya no sea necesario.

<SignatureBlock>udpBind(address: string): Promise&lt;UdpSocket&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/udp-bind/udpbind.md -->

## Manejo de errores

::: danger error
<!-- @include: ../../../.fragments/modules/net/udp-bind/error-handling.md -->
:::

Los fallos de bind rechazan con `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION` u otro código `ERR_NET_*` dedicado.
