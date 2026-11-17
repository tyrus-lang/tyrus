---
title: Tipo StorageEstimate
description: Cota de armazenamento da origem e uso atual.
---

# StorageEstimate

Representa métricas de cota e utilização de armazenamento local retornadas por `getStorageEstimate`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `quota` | `f64` | Cota total de armazenamento alocada para esta origem em bytes. |
| `usage` | `f64` | Quantidade de espaço consumida por bancos e caches locais em bytes. |



<!-- @include: ../../../../.fragments/modules/web/types/storageestimate.md -->
