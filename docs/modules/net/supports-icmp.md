---
title: supportsIcmp
description: Detect whether ICMP network probes are available.
---

# supportsIcmp

`supportsIcmp` reports whether the current environment permits the sockets required by `ping` and `traceroute`.

On Linux, the result checks both probe capabilities. On unsupported platforms or restricted sandboxes it returns `false`.

<SignatureBlock label="Signature">supportsIcmp(): boolean</SignatureBlock>

<!-- @include: ../../.fragments/modules/net/supports-icmp/supportsicmp.md -->

## Error Handling

::: danger error
<!-- @include: ../../.fragments/modules/net/supports-icmp/error-handling.md -->
:::

The capability check itself does not throw. `ping` and `traceroute` fulfill with `Err(NetError)` using `ERR_NET_UNSUPPORTED` when it returns `false`.
