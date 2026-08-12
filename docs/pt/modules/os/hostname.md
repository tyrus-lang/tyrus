---
title: hostname
description: Leia o hostname de rede da máquina através do módulo nativo tyrus:os.
---

# hostname

`hostname` devolve o hostname de rede da máquina.

<!-- @include: ../../../.fragments/modules/os/usage-hostname.md -->

## Assinatura

<SignatureBlock>hostname(): string</SignatureBlock>

::: tip Nunca falha o programa
Cai para `"unknown"` se o sistema operacional não reportar um hostname, em vez de abortar o programa.
:::
