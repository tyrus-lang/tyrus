---
title: Interfaces y Enums
description: Enums e interfaz nativos de tyrus:os — OsPlatform, OsArch y UserInfo.
---

# Interfaces y Enums

`tyrus:os` exporta dos enums nativos y una interfaz nativa.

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
