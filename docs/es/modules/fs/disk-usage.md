---
title: diskUsage
description: Gets disk usage information.
---

# diskUsage

Returns disk usage information for the filesystem containing the given path.

<SignatureBlock label="Firma">diskUsage(path: string): Result&lt;DiskUsage, FsError&gt;</SignatureBlock>

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `total` | `u64` | Espacio total del disco en bytes. |
| `used` | `u64` | Espacio usado del disco en bytes. |
| `free` | `u64` | Bytes que este proceso todavía puede escribir. El espacio reservado al superusuario no se incluye, así que `used + free` puede ser menor que `total`. |

## Example

<!-- @include: ../../../.fragments/modules/fs/disk-usage/example.md -->
