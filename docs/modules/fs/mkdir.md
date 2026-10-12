---
title: mkdir
description: Creates a new directory.
---

# mkdir

Creates a new directory at the given path. The path is resolved transparently before reaching the operating system. It returns `Err(FsError)` if creation fails; inspect the result with `match` or propagate it with `?`.

<SignatureBlock>mkdir(path: string): Result<void, FsError></SignatureBlock>

## Example

<!-- @include: ../../.fragments/modules/fs/mkdir/basic-usage.md -->
