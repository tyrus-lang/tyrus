---
title: homeDir
description: Lee el directorio home del usuario mediante el módulo nativo tyrus:os.
---

# homeDir

`homeDir` devuelve el directorio home del usuario.

<!-- @include: ../../../.fragments/modules/os/usage-home-dir.md -->

## Firma

<SignatureBlock>homeDir(): string</SignatureBlock>

::: tip Nunca falla el programa
Recurre a una cadena vacía si no puede determinarse, en lugar de abortar el programa.
:::
