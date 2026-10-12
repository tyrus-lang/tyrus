---
title: readdir
description: Reads the contents of a directory.
---

# readdir

Reads the contents of a directory and returns an array of `DirEntry` objects.

<SignatureBlock>readdir(path: string, options?: ReaddirOptions): Result&lt;DirEntry[], FsError&gt;</SignatureBlock>

## Read options

`ReaddirOptions` is an interface with one optional field:

- `recursive?: boolean`, when `true`, recursively traverses subdirectories and includes their entries in the result. Defaults to `false`.

## Example

<!-- @include: ../../../.fragments/modules/fs/readdir/basic-usage.md -->

## Error handling

::: danger error
<!-- @include: ../../../.fragments/modules/fs/readdir/error-handling.md -->
:::
