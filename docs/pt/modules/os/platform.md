---
title: platform
description: Identifique o sistema operacional alvo através do módulo nativo tyrus:os.
---

# platform

`platform` devolve o sistema operacional alvo como um enum nativo `OsPlatform`. Ele reflete o alvo para o qual este binário foi compilado, não um palpite em tempo de execução.

<!-- @include: ../../../.fragments/modules/os/usage-platform.md -->

## Assinatura

<SignatureBlock>platform(): OsPlatform</SignatureBlock>

### Membros de OsPlatform

| Membro | Significado |
|--------|-------------|
| `Linux` | Linux |
| `MacOS` | macOS |
| `Windows` | Windows |
| `Other` | Qualquer outro alvo |
