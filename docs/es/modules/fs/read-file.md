---
title: readFile
description: Lee archivos UTF-8 de forma asíncrona mediante el módulo nativo tyrus:fs.
---

# readFile

`readFile` lee un archivo de forma asíncrona y devuelve un `Promise<string>` con el contenido UTF-8 del archivo.

<SignatureBlock>readFile(path: string): Promise&lt;string&gt; throws FsError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/fs/read-file/basic-usage.md -->

## Tratamiento de errores

Si el archivo no puede leerse, la promise devuelta se rechaza con un `FsError`. El error tiene un campo `code` estable (ej: `ERR_FS_READ_FAILED`, `ERR_FS_NOT_FOUND`) y un `message` legible. Trátelo con `try`/`catch`:

::: danger error
<!-- @include: ../../../.fragments/modules/fs/read-file/error-handling.md -->
:::

## Con tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/read-file/with-explicit-types.md -->
