---
title: writeFileSync
description: Escribe archivos UTF-8 de forma síncrona mediante el módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escribe datos en un archivo. Si el archivo no existe, se crea; si existe, se sobrescribe.

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/basic-usage.md -->

## Firma

<SignatureBlock>writeFileSync(path: string, data: string): void throws FsError</SignatureBlock>

## Tratamiento de errores

Si el archivo no puede escribirse, `writeFileSync` lanza un `FsError` con un campo `code` estable. Trátelo con `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/error-handling.md -->

## Copiar un archivo

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/copy.md -->
