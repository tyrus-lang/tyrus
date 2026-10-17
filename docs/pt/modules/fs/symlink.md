---
title: symlink
description: Creates a symbolic link.
---

# symlink

Creates a symbolic link at `link` pointing to `original`. On Unix, `original` can be a file or directory. On Windows, directories require `symlink_dir`.

<SignatureBlock label="Assinatura">symlink(original: string, link: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/symlink/example.md -->
