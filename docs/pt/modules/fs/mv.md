---
title: mv
description: Moves (renames) a file or directory.
---

# mv

Moves (renames) a file or directory from `src` to `dest`. This is a rename operation on the same filesystem; for cross-device moves, the file is copied and then deleted.

<SignatureBlock label="Assinatura">mv(src: string, dest: string): Result&lt;void, FsError&gt;</SignatureBlock>

A operação retorna `Err(FsError)` quando falha; inspecione com `match` ou propague com `?`.

## Example

<!-- @include: ../../../.fragments/modules/fs/mv/basic-usage.md -->
