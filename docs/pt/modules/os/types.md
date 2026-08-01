---
title: Interfaces e Enums
description: Enums e interface nativos de tyrus:os — OsPlatform, OsArch e UserInfo.
---

# Interfaces e Enums

`tyrus:os` exporta dois enums nativos e uma interface nativa.

## OsPlatform e OsArch

`OsPlatform` e `OsArch` são devolvidos por [`platform()`](./platform.md) e [`arch()`](./arch.md). Ambos refletem o alvo para o qual este binário foi compilado, não um palpite em tempo de execução.

<!-- @include: ../../../.fragments/modules/os/types-example.md -->

### Membros de OsPlatform

| Membro | Significado |
|--------|-------------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Qualquer outro alvo |

### Membros de OsArch

| Membro | Significado |
|--------|-------------|
| `X86_64` | x86 64-bit |
| `Aarch64` | ARM 64-bit |
| `X86` | x86 32-bit |
| `Arm` | ARM 32-bit |
| `Other` | Qualquer outro alvo |

## UserInfo

`UserInfo` é devolvido por [`userInfo()`](./user-info.md): o login, o diretório home e o shell do usuário ativo numa única chamada.

<!-- @include: ../../../.fragments/modules/os/user-info-example.md -->

### Campos de UserInfo

| Campo | Tipo | Significado |
|-------|------|--------------|
| `username` | `string` | O nome de login (igual a [`userName()`](./user-name.md)). |
| `homedir` | `string` | O diretório home (igual a [`homeDir()`](./home-dir.md)). |
| `shell` | `string` | O shell padrão do usuário. |
