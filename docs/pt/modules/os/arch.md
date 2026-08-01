---
title: arch
description: Identifique a arquitetura de CPU alvo através do módulo nativo tyrus:os.
---

# arch

`arch` devolve a arquitetura de CPU alvo como um enum nativo `OsArch`. Ele reflete o alvo para o qual este binário foi compilado, não um palpite em tempo de execução.

<!-- @include: ../../../.fragments/modules/os/usage-arch.md -->

## Assinatura

```tyrus
arch(): OsArch
```

Veja [Interfaces e Enums](./types.md) para a lista completa dos membros de `OsArch`.
