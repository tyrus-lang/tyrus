---
title: resolve
description: Resolve a host name through the system resolver.
---

# resolve

## Name

`resolve` resolves a host name or address into textual addresses.

## Description

Resolution runs asynchronously and accepts an optional timeout in milliseconds. Failures reject with a structured `NetError`.

## Signature

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]> throws NetError</SignatureBlock>

## Code example

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length);
}
```

## Error example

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

Typical failures include `ERR_NET_RESOLVE` and `ERR_NET_TIMEOUT`.
