---
title: arch
description: Identify the target CPU architecture through the native tyrus:os module.
---

# arch

`arch` returns the target CPU architecture as a native `OsArch` enum. It reflects the target this binary was compiled for, not a runtime guess.

<!-- @include: ../../.fragments/modules/os/usage-arch.md -->

## Signature

```tyrus
arch(): OsArch
```

See [Interfaces and Enums](./types.md) for the full list of `OsArch` members.
