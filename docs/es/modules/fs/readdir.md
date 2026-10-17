---
title: readdir
description: Reads the contents of a directory.
---

# readdir

Reads the contents of a directory and returns an array of `DirEntry` objects.

<SignatureBlock label="Firma">readdir(path: string, options?: ReaddirOptions): Result&lt;DirEntry[], FsError&gt;</SignatureBlock>

## Read options

`ReaddirOptions` is an interface with one optional field:

- `recursive?: boolean`, when `true`, recursively traverses subdirectories and includes their entries in the result. Defaults to `false`.

## Entradas de directorio

Cada `DirEntry` tiene los campos de solo lectura `name: string` y `type: DirEntryType`. `DirEntryType` es un enum con los miembros `File`, `Directory`, `Symlink` y `Other`, que permite identificar el tipo de entrada sin inspeccionar su nombre.

## Example

<!-- @include: ../../../.fragments/modules/fs/readdir/basic-usage.md -->

## Error handling

::: danger error
<!-- @include: ../../../.fragments/modules/fs/readdir/error-handling.md -->
:::
