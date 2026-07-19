---
title: writeFileSync
description: Escribe archivos UTF-8 mediante el módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escribe datos string en un archivo mediante el módulo nativo de filesystem.

<!-- @include: ../../../.fragments/modules/fs/write-file-basic.md -->

## Firma

<!-- @include: ../../../.fragments/modules/fs/write-file-signature.md -->

El argumento `encoding` es obligatorio y acepta `"utf8"` y `"utf-8"`.

::: warning Mantén stdout limpio
Usa escritura de archivos para artefactos y `console.log` para salida normal del programa. Los errores de filesystem en runtime se escriben en stderr.
:::

## Copiar un archivo

<!-- @include: ../../../.fragments/modules/fs/write-file-copy.md -->
