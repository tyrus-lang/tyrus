---
title: glob
description: Finds files matching a glob pattern.
---

# glob

Matches file and directory names against a glob pattern. The pattern is resolved transparently before matching. Supports `*` (matches any characters except `/`) and `**` (matches any number of directories).

<SignatureBlock label="Assinatura">glob(pattern: string): string[]</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/glob/example.md -->
