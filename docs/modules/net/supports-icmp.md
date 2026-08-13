---
title: supportsIcmp
description: Detect whether ICMP network probes are available.
---

# supportsIcmp

`supportsIcmp` reports whether the current environment permits the sockets required by `ping` and `traceroute`.

On Linux, the result checks both probe capabilities. On unsupported platforms or restricted sandboxes it returns `false`.

<SignatureBlock>supportsIcmp(): boolean</SignatureBlock>

```tyrus
import { supportsIcmp } from "tyrus:net";

if (supportsIcmp()) {
    console.log("network probes available"); // "network probes available"
}
```

## Error Handling

::: danger error
```tyrus
import { ping, supportsIcmp } from "tyrus:net";

async function probe(): Promise<void> {
    if (!supportsIcmp()) {
        console.log("ERR_NET_UNSUPPORTED"); // "ERR_NET_UNSUPPORTED"
        return;
    }
    await ping("127.0.0.1");
}
```
:::

The capability check itself does not throw. Probe functions reject with `ERR_NET_UNSUPPORTED` when it returns `false`.
