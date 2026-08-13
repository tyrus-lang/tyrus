---
title: removeAll
description: Recursively removes a directory and all its contents.
---

# removeAll

Recursively removes a directory and all of its contents. This is equivalent to `rm(path, { recursive: true })` but does not accept options.

<SignatureBlock>removeAll(path: string): void throws FsError</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/remove-all/basic-usage.md -->
