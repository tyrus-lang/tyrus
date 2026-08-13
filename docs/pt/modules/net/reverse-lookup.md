---
title: reverseLookup
description: Resolve um endereço textual de volta para um nome de host.
---

# reverseLookup

`reverseLookup` realiza uma resolução reversa de nome para um endereço.

A resolução é assíncrona e aceita um timeout opcional em milissegundos. Falhas rejeitam com um `NetError` estruturado.

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name); // "localhost"
}
```

## Tratamento de erro

::: danger error
```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    try {
        await reverseLookup("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_RESOLVE"
    }
}
```
:::

Falhas comuns incluem `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE` e `ERR_NET_TIMEOUT`.
