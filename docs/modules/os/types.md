---
title: Interfaces and Enums
description: Native enums and interfaces from tyrus:os — OsPlatform, OsArch, UserInfo, CpuInfo, BatteryInfo, and NetworkInterface.
---

# Interfaces and Enums

`tyrus:os` exports two native enums and four native interfaces.

::: tip Interfaces must be imported by name
Unlike the enums above, `UserInfo`, `CpuInfo`, `BatteryInfo`, and `NetworkInterface` are not available until the file imports them explicitly — `import { CpuInfo, cpus } from "tyrus:os";`, not just `cpus`. This applies even without writing the type name in an annotation: `const cores = cpus(); cores[0].model` still requires `CpuInfo` to be imported, since resolving `.model` needs its field list.
:::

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

## CpuInfo

`CpuInfo` is the element type of the array returned by [`cpus()`](./cpus.md): one entry per logical CPU core.

<!-- @include: ../../.fragments/modules/os/usage-cpus.md -->

### CpuInfo Fields

| Field | Type | Meaning |
|-------|------|---------|
| `model` | `string` | The CPU model name (e.g. `"Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz"`). |
| `speed` | `u32` | The core's frequency, in MHz. |

## BatteryInfo

`BatteryInfo` is returned by [`battery()`](./battery.md).

<!-- @include: ../../.fragments/modules/os/usage-battery.md -->

### BatteryInfo Fields

| Field | Type | Meaning |
|-------|------|---------|
| `level` | `f32` | State of charge, from `0.0` to `1.0`. |
| `charging` | `boolean` | Whether the battery is currently charging. |
| `timeToFull` | `u32?` | Seconds until full, absent unless currently charging. |
| `timeToEmpty` | `u32?` | Seconds until empty, absent unless currently discharging. |

## NetworkInterface

`NetworkInterface` is the element type of the array returned by [`networkInterfaces()`](./network-interfaces.md): one entry per local IP address, so an adapter with both an IPv4 and an IPv6 address contributes two entries.

<!-- @include: ../../.fragments/modules/os/usage-network-interfaces.md -->

### NetworkInterface Fields

| Field | Type | Meaning |
|-------|------|---------|
| `name` | `string` | The adapter's name (e.g. `"eth0"`, `"en0"`, `"Wi-Fi"`). |
| `address` | `string` | The local IP address. |
| `netmask` | `string` | The subnet mask for `address`. |
| `family` | `string` | Either `"IPv4"` or `"IPv6"`. |
