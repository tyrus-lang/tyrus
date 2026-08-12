---
title: readFileSync
description: Lee archivos UTF-8 de forma síncrona mediante el módulo nativo tyrus:fs.
---

# readFileSync

`readFileSync` lee un archivo y devuelve su contenido UTF-8 como string.

<SignatureBlock>readFileSync(path: string): string throws FsError</SignatureBlock>



<!-- @include: ../../../.fragments/modules/fs/read-file-sync/basic-usage.md -->
## Tratamiento de errores

Si el archivo no puede leerse, `readFileSync` lanza un `FsError` con un campo `code` estable (ej: `ERR_FS_READ_FAILED`, `ERR_FS_NOT_FOUND`) y un `message` legible. Trátelo con `try`/`catch`:

::: danger error
<!-- @include: ../../../.fragments/modules/fs/read-file-sync/error-handling.md -->
:::

## Con tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/read-file-sync/with-explicit-types.md -->
