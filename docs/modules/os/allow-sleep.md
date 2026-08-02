---
title: allowSleep
description: Reverse preventSleep through the native tyrus:os module.
---

# allowSleep

`allowSleep` reverses [`preventSleep`](./prevent-sleep.md), letting the system sleep normally again.

<!-- @include: ../../.fragments/modules/os/usage-allow-sleep.md -->

## Signature

```tyrus
allowSleep(): void throws OsError
```

Idempotent: calling this with nothing inhibited is a no-op success, matching `preventSleep`'s own idempotence.
