---
title: resolve
description: Resolve a host name through the system resolver.
---

# resolve

`resolve` resolves a host name or address into textual addresses.

Resolution runs asynchronously and accepts an optional timeout in milliseconds. Failures reject with a structured `NetError`.

<SignatureBlock>resolve(host: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, resolve } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const addresses: string[] = await resolve("localhost", 1000);
    console.log(addresses.length); // 1
}
```

## Error Handling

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

Typical failures include `ERR_NET_RESOLVE` and `ERR_NET_TIMEOUT`.
