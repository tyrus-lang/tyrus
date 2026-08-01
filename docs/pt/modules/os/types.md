---
title: OsPlatform e OsArch
description: Enums nativos de plataforma e arquitetura alvo do tyrus:os.
---

# OsPlatform e OsArch

`OsPlatform` e `OsArch` são enums nativos devolvidos por [`platform()`](./platform.md) e [`arch()`](./arch.md). Ambos refletem o alvo para o qual este binário foi compilado, não um palpite em tempo de execução.

<!-- @include: ../../../.fragments/modules/os/types-example.md -->

## Membros de OsPlatform

| Membro | Significado |
|--------|-------------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Qualquer outro alvo |

## Membros de OsArch

| Membro | Significado |
|--------|-------------|
| `X86_64` | x86 64-bit |
| `Aarch64` | ARM 64-bit |
| `X86` | x86 32-bit |
| `Arm` | ARM 32-bit |
| `Other` | Qualquer outro alvo |
