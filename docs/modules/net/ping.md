---
title: ping
description: Measure one ICMP Echo round trip.
---

# ping

`ping` sends one ICMP Echo request and returns its round-trip time in milliseconds.

The function is available when `supportsIcmp()` is true. It is implemented on Linux and rejects recoverably when the platform or sandbox does not provide the required capability.

<SignatureBlock>ping(address: string, timeoutMs?: u64): Promise&lt;u64&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, ping, supportsIcmp } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const milliseconds: u64 = await ping("127.0.0.1", 1000);
        console.log(milliseconds); // 0
    }
}
```

## Error Handling

::: danger error
```tyrus
import { NetError, ping } from "tyrus:net";

async function measure(): Promise<void> throws NetError {
    try {
        await ping("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
:::

Failures use `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT`, or `ERR_NET_UNSUPPORTED`.
