---
title: reverseLookup
description: Resuelve una dirección textual de vuelta a un nombre de host.
---

# reverseLookup

`reverseLookup` realiza una resolución inversa de nombre para una dirección.

La resolución es asíncrona y acepta un timeout opcional en milisegundos. Los fallos rechazan con un `NetError` estructurado.

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string&gt; throws NetError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/net/reverse-lookup/reverselookup.md -->

## Manejo de errores

::: danger error
<!-- @include: ../../../.fragments/modules/net/reverse-lookup/error-handling.md -->
:::

Los fallos habituales incluyen `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE` y `ERR_NET_TIMEOUT`.
