---
title: mv
description: Moves (renames) a file or directory.
---

# mv

Moves (renames) a file or directory from `src` to `dest`. This is a rename operation on the same filesystem; for cross-device moves, the file is copied and then deleted.

<SignatureBlock label="Firma">mv(src: string, dest: string): Result&lt;void, FsError&gt;</SignatureBlock>

La operación devuelve `Err(FsError)` si falla; inspecciónela con `match` o propáguela con `?`.

## Example

<!-- @include: ../../../.fragments/modules/fs/mv/basic-usage.md -->
