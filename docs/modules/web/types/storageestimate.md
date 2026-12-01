---
title: Type StorageEstimate
description: Origin storage quota and current usage.
---

# StorageEstimate

Represents client quota and usage metrics returned by `getStorageEstimate`:

| Field | Type | Description |
|-------|------|-------------|
| `quota` | `f64` | Total storage quota allocated to this site in bytes. |
| `usage` | `f64` | Current storage space consumed by client databases and caches in bytes. |



<!-- @include: ../../../.fragments/modules/web/types/storageestimate.md -->
