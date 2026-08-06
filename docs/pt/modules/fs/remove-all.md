---
title: removeAll
description: Recursively removes a directory and all its contents.
---

# removeAll

<SignatureBlock>removeAll(path: string): void throws FsError</SignatureBlock>

Recursively removes a directory and all of its contents. This is equivalent to `rm(path, { recursive: true })` but does not accept options.

## Example

<!-- @include: ../../../.fragments/modules/fs/remove-all/basic-usage.md -->
