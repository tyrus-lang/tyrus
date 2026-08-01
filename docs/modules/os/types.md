---
title: Interfaces and Enums
description: Native enums and interfaces from tyrus:os — OsPlatform, OsArch, and UserInfo.
---

# Interfaces and Enums

`tyrus:os` exports two native enums and one native interface.

## OsPlatform and OsArch

`OsPlatform` and `OsArch` are returned by [`platform()`](./platform.md) and [`arch()`](./arch.md). Both reflect the target this binary was compiled for, not a runtime guess.

<!-- @include: ../../.fragments/modules/os/types-example.md -->

### OsPlatform Members

| Member | Meaning |
|--------|---------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Any other target |

### OsArch Members

| Member | Meaning |
|--------|---------|
| `X86_64` | 64-bit x86 |
| `Aarch64` | 64-bit ARM |
| `X86` | 32-bit x86 |
| `Arm` | 32-bit ARM |
| `Other` | Any other target |

## UserInfo

`UserInfo` is returned by [`userInfo()`](./user-info.md): the active user's login, home directory, and shell in one call.

<!-- @include: ../../.fragments/modules/os/user-info-example.md -->

### UserInfo Fields

| Field | Type | Meaning |
|-------|------|---------|
| `username` | `string` | The login name (same as [`userName()`](./user-name.md)). |
| `homedir` | `string` | The home directory (same as [`homeDir()`](./home-dir.md)). |
| `shell` | `string` | The user's default shell. |
