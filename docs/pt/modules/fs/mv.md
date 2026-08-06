---
title: mv
description: Moves (renames) a file or directory.
---

# mv

<SignatureBlock>mv(src: string, dest: string): void throws FsError</SignatureBlock>

Moves (renames) a file or directory from `src` to `dest`. This is a rename operation on the same filesystem; for cross-device moves, the file is copied and then deleted.

## Example

<!-- @include: ../../../.fragments/modules/fs/mv/basic-usage.md -->
