---
title: platform
description: Identify the target operating system through the native tyrus:os module.
---

# platform

`platform` returns the target operating system as a native `OsPlatform` enum. It reflects the target this binary was compiled for, not a runtime guess.

<!-- @include: ../../.fragments/modules/os/usage-platform.md -->

## Signature

```tyrus
platform(): OsPlatform
```

See [Interfaces and Enums](./types.md) for the full list of `OsPlatform` members.
