---
title: readlink
description: Reads a symbolic link target.
---

# readlink

Returns the target path that a symbolic link points to. If the path is not a symbolic link or cannot be read, returns an empty string (no error thrown).

<SignatureBlock label="Assinatura">readlink(path: string): string</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/readlink/example.md -->
