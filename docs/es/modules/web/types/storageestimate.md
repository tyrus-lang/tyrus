---
title: Tipo StorageEstimate
description: Cuota de almacenamiento del origen y uso actual.
---

# StorageEstimate

Representa métricas de cuota y uso de almacenamiento local devueltas por `getStorageEstimate`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `quota` | `f64` | Cuota total de almacenamiento asignada a este sitio en bytes. |
| `usage` | `f64` | Espacio consumido actualmente por bases de datos y cachés locales en bytes. |



<!-- @include: ../../../../.fragments/modules/web/types/storageestimate.md -->
