---
title: Interfaces y Enums
description: Enums e interfaces nativos de tyrus:os — OsPlatform, OsArch, UserInfo, CpuInfo y BatteryInfo.
---

# Interfaces y Enums

`tyrus:os` exporta dos enums nativos y tres interfaces nativas.

## OsPlatform y OsArch

`OsPlatform` y `OsArch` son devueltos por [`platform()`](./platform.md) y [`arch()`](./arch.md). Ambos reflejan el objetivo para el cual se compiló este binario, no una suposición en tiempo de ejecución.

<!-- @include: ../../../.fragments/modules/os/types-example.md -->

### Miembros de OsPlatform

| Miembro | Significado |
|---------|-------------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Cualquier otro objetivo |

### Miembros de OsArch

| Miembro | Significado |
|---------|-------------|
| `X86_64` | x86 de 64 bits |
| `Aarch64` | ARM de 64 bits |
| `X86` | x86 de 32 bits |
| `Arm` | ARM de 32 bits |
| `Other` | Cualquier otro objetivo |

## UserInfo

`UserInfo` es devuelto por [`userInfo()`](./user-info.md): el login, el directorio home y el shell del usuario activo en una sola llamada.

<!-- @include: ../../../.fragments/modules/os/user-info-example.md -->

### Campos de UserInfo

| Campo | Tipo | Significado |
|-------|------|-------------|
| `username` | `string` | El nombre de login (igual a [`userName()`](./user-name.md)). |
| `homedir` | `string` | El directorio home (igual a [`homeDir()`](./home-dir.md)). |
| `shell` | `string` | El shell predeterminado del usuario. |

## CpuInfo

`CpuInfo` es el tipo de los elementos del array devuelto por [`cpus()`](./cpus.md): una entrada por núcleo lógico de CPU.

<!-- @include: ../../../.fragments/modules/os/usage-cpus.md -->

### Campos de CpuInfo

| Campo | Tipo | Significado |
|-------|------|-------------|
| `model` | `string` | El nombre del modelo de la CPU (ej.: `"Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz"`). |
| `speed` | `u32` | La frecuencia del núcleo, en MHz. |

## BatteryInfo

`BatteryInfo` es devuelto por [`battery()`](./battery.md).

<!-- @include: ../../../.fragments/modules/os/usage-battery.md -->

### Campos de BatteryInfo

| Campo | Tipo | Significado |
|-------|------|-------------|
| `level` | `f32` | Estado de carga, de `0.0` a `1.0`. |
| `charging` | `boolean` | Si la batería está cargando en este momento. |
| `timeToFull` | `u32?` | Segundos hasta completar la carga, ausente a menos que esté cargando. |
| `timeToEmpty` | `u32?` | Segundos hasta agotarse, ausente a menos que esté descargando. |
