---
title: diskUsage
description: Gets disk usage information.
---

# diskUsage

Returns disk usage information for the filesystem containing the given path.

<SignatureBlock>diskUsage(path: string): DiskUsage throws FsError</SignatureBlock>

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `total` | `u64` | Total disk space in bytes. |
| `used` | `u64` | Used disk space in bytes. |
| `free` | `u64` | Free disk space in bytes. |

## Example

<!-- @include: ../../../.fragments/modules/fs/disk-usage/example.md -->
