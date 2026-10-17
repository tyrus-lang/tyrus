---
title: removeAll
description: Recursively removes a directory and all its contents.
---

# removeAll

Recursively removes a directory and all of its contents. This is equivalent to `rm(path, { recursive: true })` but does not accept options.

<SignatureBlock label="Assinatura">removeAll(path: string): Result&lt;void, FsError&gt;</SignatureBlock>

A operação retorna `Err(FsError)` quando falha; inspecione com `match` ou propague com `?`.

## Example

<!-- @include: ../../../.fragments/modules/fs/remove-all/basic-usage.md -->
