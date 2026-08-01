---
title: OsPlatform y OsArch
description: Enums nativos de plataforma y arquitectura objetivo de tyrus:os.
---

# OsPlatform y OsArch

`OsPlatform` y `OsArch` son enums nativos devueltos por [`platform()`](./platform.md) y [`arch()`](./arch.md). Ambos reflejan el objetivo para el cual se compiló este binario, no una suposición en tiempo de ejecución.

<!-- @include: ../../../.fragments/modules/os/types-example.md -->

## Miembros de OsPlatform

| Miembro | Significado |
|---------|-------------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Cualquier otro objetivo |

## Miembros de OsArch

| Miembro | Significado |
|---------|-------------|
| `X86_64` | x86 de 64 bits |
| `Aarch64` | ARM de 64 bits |
| `X86` | x86 de 32 bits |
| `Arm` | ARM de 32 bits |
| `Other` | Cualquier otro objetivo |
