---
title: traceroute
description: Trace IPv4 hops with UDP probes and ICMP responses.
---

# traceroute

`traceroute` reports responding IPv4 hops using UDP probes with increasing TTL values.

The result contains at most 30 hops. A hop that does not answer before the timeout is represented by `"*"`. The function is available when `supportsIcmp()` is true.

<SignatureBlock>traceroute(address: string, timeoutMs?: u64): Promise&lt;string[]&gt; throws NetError</SignatureBlock>

```tyrus
import { NetError, supportsIcmp, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    if (supportsIcmp()) {
        const hops: string[] = await traceroute("127.0.0.1", 1000);
        console.log(hops.length); // 1
    }
}
```

## Error Handling

::: danger error
```tyrus
import { NetError, traceroute } from "tyrus:net";

async function trace(): Promise<void> throws NetError {
    try {
        await traceroute("not-an-address", 1000);
    } catch (error: NetError) {
        console.log(error.code); // "ERR_NET_INVALID_ADDRESS"
    }
}
```
:::

Failures use `ERR_NET_INVALID_ADDRESS`, `ERR_NET_PERMISSION`, `ERR_NET_TIMEOUT`, or `ERR_NET_UNSUPPORTED`.
