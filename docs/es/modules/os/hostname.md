---
title: hostname
description: Lee el hostname de red de la máquina mediante el módulo nativo tyrus:os.
---

# hostname

`hostname` devuelve el hostname de red de la máquina.

<!-- @include: ../../../.fragments/modules/os/usage-hostname.md -->

## Firma

<SignatureBlock>hostname(): string</SignatureBlock>

::: tip Nunca falla el programa
Recurre a `"unknown"` si el sistema operativo no reporta un hostname, en lugar de abortar el programa.
:::
