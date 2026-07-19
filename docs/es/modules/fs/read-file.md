---
title: readFileSync
description: Lee archivos UTF-8 mediante el módulo nativo tyrus:fs.
---

# readFileSync

`readFileSync` lee un archivo mediante el módulo nativo de filesystem y devuelve su contenido como string.

<!-- @include: ../../../.fragments/modules/fs/basic-usage.md -->

## Firma

<!-- @include: ../../../.fragments/modules/fs/signature.md -->

`encoding` acepta `"utf8"` y `"utf-8"`.

::: danger Falla de runtime
Si el archivo no puede leerse, el programa generado escribe el error de filesystem en stderr y termina con status distinto de cero.
:::

## Con tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/with-explicit-types.md -->
