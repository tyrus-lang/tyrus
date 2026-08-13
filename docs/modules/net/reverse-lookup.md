---
title: reverseLookup
description: Resolve a textual address back to a host name.
---

# reverseLookup

`reverseLookup` performs a reverse name lookup for an address.

The lookup runs asynchronously and accepts an optional timeout in milliseconds. Failures reject with a structured `NetError`.

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise<void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name); // "localhost"
}
```

## Error Handling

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

Typical failures include `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE`, and `ERR_NET_TIMEOUT`.
