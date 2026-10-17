---
title: cp
description: Copies a file or directory.
---

# cp

Copies a file or directory from `src` to `dest`. For directories, use `{ recursive: true }`.

<SignatureBlock label="Firma">cp(src: string, dest: string, options?: CpOptions): Result&lt;void, FsError&gt;</SignatureBlock>

La operación devuelve `Err(FsError)` si falla; inspecciónela con `match` o propáguela con `?`.

## Options

`CpOptions` is an interface with two optional fields:

- `recursive?: boolean`, when `true`, copies directories recursively. Required for directory sources. Defaults to `false`.
- `force?: boolean`, when `true`, overwrites existing files at the destination. Defaults to `false`.

## Example

<!-- @include: ../../../.fragments/modules/fs/cp/basic-usage.md -->
