---
title: appendFile
description: Añade datos a un archivo de forma asíncrona mediante el módulo nativo tyrus:fs.
---

# appendFile

`appendFile` añade datos a un archivo de forma asíncrona. Si el archivo no existe, se crea.

<!-- @include: ../../../.fragments/modules/fs/append-file/basic-usage.md -->

## Firma

<SignatureBlock>appendFile(path: string, data: string): Promise&lt;void&gt; throws FsError</SignatureBlock>

## Tratamiento de errores

Si el archivo no puede añadirse, la promise devuelta se rechaza con un `FsError`. Trátelo con `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/append-file/error-handling.md -->
