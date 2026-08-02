---
title: systemFonts
description: Lista as fontes instaladas no sistema através do módulo nativo tyrus:os.
---

# systemFonts

`systemFonts` lista as fontes instaladas no sistema.

<!-- @include: ../../../.fragments/modules/os/usage-system-fonts.md -->

## Assinatura

```tyrus
systemFonts(): FontInfo[]
```

Retorna um [`FontInfo`](./types.md#fontinfo) por face de fonte — uma família com variantes regular/bold/italic/bold-italic contribui com uma entrada por variante, não uma por família.

::: tip Um array vazio é um resultado válido
Uma máquina headless pode plausivelmente não ter nenhuma fonte instalada — isso não é uma condição de erro.
:::
