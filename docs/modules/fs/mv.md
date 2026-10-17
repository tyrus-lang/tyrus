---
title: mv
description: Moves (renames) a file or directory.
---

# mv

Moves (renames) a file or directory from `src` to `dest`. This is a rename operation on the same filesystem; for cross-device moves, the file is copied and then deleted.

<SignatureBlock label="Signature">mv(src: string, dest: string): Result&lt;void, FsError&gt;</SignatureBlock>

The operation returns `Err(FsError)` on failure; inspect it with `match` or propagate it with `?`.

## Example

<!-- @include: ../../.fragments/modules/fs/mv/basic-usage.md -->
