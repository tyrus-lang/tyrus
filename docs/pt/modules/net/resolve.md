---
title: resolve
description: Resolve um nome de host pelo resolvedor do sistema.
---

# resolve

## Nome

`resolve` resolve um nome de host ou endereço em endereços textuais.

## Descrição

A resolução é assíncrona e aceita um timeout opcional em milissegundos. Falhas rejeitam com um `NetError` estruturado.

## Assinatura

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length);
}
```

## Exemplo de erro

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

Falhas comuns incluem `ERR_NET_RESOLVE` e `ERR_NET_TIMEOUT`.
