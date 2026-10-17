---
title: diff
description: Compares two files or directories.
---

# diff

Compares two files or directories and returns a `DiffResult` describing the differences.

<SignatureBlock label="Assinatura">diff(path1: string, path2: string): Result&lt;DiffResult, FsError&gt;</SignatureBlock>

## DiffResult fields

| Field | Type | Description |
|-------|------|-------------|
| `added` | `string[]` | Files present in path1 but not path2. |
| `removed` | `string[]` | Files present in path2 but not path1. |
| `modified` | `string[]` | Files present in both but with different contents. |
| `unchanged` | `string[]` | Files present in both with identical contents. |

## Example

<!-- @include: ../../../.fragments/modules/fs/diff/example.md -->
