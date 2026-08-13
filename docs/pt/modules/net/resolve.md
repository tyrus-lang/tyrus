---
title: resolve
description: Resolve um nome de host pelo resolvedor do sistema.
---

# resolve

`resolve` resolve um nome de host ou endereço em endereços textuais.

A resolução é assíncrona e aceita um timeout opcional em milissegundos. Falhas rejeitam com um `NetError` estruturado.

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length); // 1
}
```

## Tratamento de erro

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

Falhas comuns incluem `ERR_NET_RESOLVE` e `ERR_NET_TIMEOUT`.
