---
title: stat
description: Gets file statistics.
---

# stat

Returns statistics about a file or directory. If the path does not exist or cannot be accessed, a zeroed `FileStats` struct is returned (no error thrown).

When `path` is a symbolic link, the statistics describe its target and `isSymlink` is `true` for the original path.

<SignatureBlock label="Signature">stat(path: string): FileStats</SignatureBlock>

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `size` | `u64` | File size in bytes. |
| `isFile` | `boolean` | True if the path is a file. |
| `isDirectory` | `boolean` | True if the path is a directory. |
| `isSymlink` | `boolean` | True if the path is a symbolic link. |
| `modified` | `u64` | Last modification time (Unix epoch seconds). |
| `created` | `u64` | Creation time (Unix epoch seconds). |
| `permissions` | `u32` | File permission bits. |

For an accessible path on non-Unix platforms, `permissions` is `0`; this API exposes POSIX permission bits and does not translate Windows ACLs.

## Example

<!-- @include: ../../.fragments/modules/fs/stat/example.md -->
