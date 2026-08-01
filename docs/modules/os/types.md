---
title: OsPlatform and OsArch
description: Native enums for target platform and architecture from tyrus:os.
---

# OsPlatform and OsArch

`OsPlatform` and `OsArch` are native enums returned by [`platform()`](./platform.md) and [`arch()`](./arch.md). Both reflect the target this binary was compiled for, not a runtime guess.

<!-- @include: ../../.fragments/modules/os/types-example.md -->

## OsPlatform Members

| Member | Meaning |
|--------|---------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Any other target |

## OsArch Members

| Member | Meaning |
|--------|---------|
| `X86_64` | 64-bit x86 |
| `Aarch64` | 64-bit ARM |
| `X86` | 32-bit x86 |
| `Arm` | 32-bit ARM |
| `Other` | Any other target |
