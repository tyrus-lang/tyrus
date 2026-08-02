---
title: networkInterfaces
description: List active network interfaces and their local IP addresses through the native tyrus:os module.
---

# networkInterfaces

`networkInterfaces` returns one `NetworkInterface` per local IP address found on every active network adapter — an adapter with both an IPv4 and an IPv6 address contributes two entries.

<!-- @include: ../../.fragments/modules/os/usage-network-interfaces.md -->

## Signature

```tyrus
networkInterfaces(): NetworkInterface[]
```

See [Interfaces and Enums](./types.md) for `NetworkInterface`'s fields.
