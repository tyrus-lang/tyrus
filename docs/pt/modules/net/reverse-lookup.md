---
title: reverseLookup
description: Resolve um endereço textual de volta para um nome de host.
---

# reverseLookup

## Nome

`reverseLookup` realiza uma resolução reversa de nome para um endereço.

## Descrição

A resolução é assíncrona e aceita um timeout opcional em milissegundos. Falhas rejeitam com um `NetError` estruturado.

## Assinatura

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string> throws NetError</SignatureBlock>

## Exemplo de código

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name);
}
```

## Exemplo de erro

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

Falhas comuns incluem `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE` e `ERR_NET_TIMEOUT`.
