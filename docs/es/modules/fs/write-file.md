---
title: writeFile
description: Escribe archivos UTF-8 de forma asíncrona mediante el módulo nativo tyrus:fs.
---

# writeFile

`writeFile` escribe datos en un archivo de forma asíncrona. Si el archivo no existe, se crea; si existe, se sobrescribe.

<SignatureBlock>writeFile(path: string, data: string): Promise&lt;void&gt; throws FsError</SignatureBlock>



<!-- @include: ../../../.fragments/modules/fs/write-file/basic-usage.md -->
## Tratamiento de errores

Si el archivo no puede escribirse, la promise devuelta se rechaza con un `FsError`. Trátelo con `try`/`catch`:

::: danger error
<!-- @include: ../../../.fragments/modules/fs/write-file/error-handling.md -->
:::

## Copiar un archivo

<!-- @include: ../../../.fragments/modules/fs/write-file/copy.md -->
