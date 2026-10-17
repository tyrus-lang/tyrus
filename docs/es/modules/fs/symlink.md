---
title: symlink
description: Crea un enlace simbólico.
---

# symlink

Crea un enlace simbólico en `link` que apunta a `original`. En Unix, `original` puede ser un archivo o un directorio. En Windows, los directorios requieren `symlink_dir`.

<SignatureBlock label="Firma">symlink(original: string, link: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Ejemplo

<!-- @include: ../../../.fragments/modules/fs/symlink/example.md -->
