---
title: supportsIcmp
description: Detecta si las sondas de red ICMP están disponibles.
---

# supportsIcmp

`supportsIcmp` informa si el entorno actual permite los sockets necesarios para `ping` y `traceroute`.

En Linux, el resultado verifica ambas capacidades de sondeo. En plataformas no compatibles o sandboxes restringidos devuelve `false`.

<SignatureBlock>supportsIcmp(): boolean</SignatureBlock>

```tyrus
import { supportsIcmp } from "tyrus:net";

if (supportsIcmp()) {
    console.log("network probes available"); // "network probes available"
}
```

## Manejo de errores

::: danger error
```tyrus
import { ping, supportsIcmp } from "tyrus:net";

async function probe(): Promise<void> {
    if (!supportsIcmp()) {
        console.log("ERR_NET_UNSUPPORTED"); // "ERR_NET_UNSUPPORTED"
        return;
    }
    await ping("127.0.0.1");
}
```
:::

La comprobación de capacidad no lanza errores. Las sondas rechazan con `ERR_NET_UNSUPPORTED` cuando devuelve `false`.
