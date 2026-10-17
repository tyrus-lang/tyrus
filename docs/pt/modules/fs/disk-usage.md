---
title: diskUsage
description: Gets disk usage information.
---

# diskUsage

Returns disk usage information for the filesystem containing the given path.

<SignatureBlock label="Assinatura">diskUsage(path: string): Result&lt;DiskUsage, FsError&gt;</SignatureBlock>

## Fields

| Field | Type | Description |
|-------|------|-------------|
| `total` | `u64` | Espaço total do disco em bytes. |
| `used` | `u64` | Espaço usado do disco em bytes. |
| `free` | `u64` | Bytes que este processo ainda pode gravar. O espaço reservado ao superusuário não entra, então `used + free` pode ser menor que `total`. |

## Example

<!-- @include: ../../../.fragments/modules/fs/disk-usage/example.md -->
