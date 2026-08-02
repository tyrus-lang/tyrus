---
title: Interfaces e Enums
description: Enums e interfaces nativos de tyrus:os — OsPlatform, OsArch, UserInfo, CpuInfo e BatteryInfo.
---

# Interfaces e Enums

`tyrus:os` exporta dois enums nativos e três interfaces nativas.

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

## CpuInfo

`CpuInfo` é o tipo dos elementos do array devolvido por [`cpus()`](./cpus.md): uma entrada por núcleo lógico de CPU.

<!-- @include: ../../../.fragments/modules/os/usage-cpus.md -->

### Campos de CpuInfo

| Campo | Tipo | Significado |
|-------|------|-------------|
| `model` | `string` | O nome do modelo da CPU (ex.: `"Intel(R) Core(TM) i5-10400F CPU @ 2.90GHz"`). |
| `speed` | `u32` | A frequência do núcleo, em MHz. |

## BatteryInfo

`BatteryInfo` é devolvido por [`battery()`](./battery.md).

<!-- @include: ../../../.fragments/modules/os/usage-battery.md -->

### Campos de BatteryInfo

| Campo | Tipo | Significado |
|-------|------|-------------|
| `level` | `f32` | Estado de carga, de `0.0` a `1.0`. |
| `charging` | `boolean` | Se a bateria está carregando no momento. |
| `timeToFull` | `u32?` | Segundos até completar a carga, ausente a menos que esteja carregando. |
| `timeToEmpty` | `u32?` | Segundos até esgotar, ausente a menos que esteja descarregando. |
