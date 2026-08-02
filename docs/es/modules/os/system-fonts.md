---
title: systemFonts
description: Lista las fuentes instaladas en el sistema mediante el módulo nativo tyrus:os.
---

# systemFonts

`systemFonts` lista las fuentes instaladas en el sistema.

<!-- @include: ../../../.fragments/modules/os/usage-system-fonts.md -->

## Firma

```tyrus
systemFonts(): FontInfo[]
```

Devuelve un [`FontInfo`](./types.md#fontinfo) por cada face de fuente — una familia con variantes regular/bold/italic/bold-italic contribuye con una entrada por variante, no una por familia.

::: tip Un array vacío es un resultado válido
Una máquina headless plausiblemente puede no tener ninguna fuente instalada — eso no es una condición de error.
:::
