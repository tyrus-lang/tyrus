---
title: reverseLookup
description: Resolve a textual address back to a host name.
---

# reverseLookup

## Name

`reverseLookup` performs a reverse name lookup for an address.

## Description

The lookup runs asynchronously and accepts an optional timeout in milliseconds. Failures reject with a structured `NetError`.

## Signature

<SignatureBlock>reverseLookup(address: string, timeoutMs?: u64): Promise&lt;string> throws NetError</SignatureBlock>

## Code example

```tyrus
import { NetError, reverseLookup } from "tyrus:net";

async function lookup(): Promise&lt;void> throws NetError {
    const name: string = await reverseLookup("127.0.0.1", 1000);
    console.log(name);
}
```

## Error example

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

Typical failures include `ERR_NET_INVALID_ADDRESS`, `ERR_NET_RESOLVE`, and `ERR_NET_TIMEOUT`.
