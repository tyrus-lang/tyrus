---
title: timSort
description: "Ordenación híbrida por comparación en tyrus:algorithm."
---

# timSort

`timSort(values)` devuelve una copia creciente usando una ordenación híbrida optimizada.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) en el peor caso |

<!-- @include: ../../../.fragments/modules/algorithm/tim-sort/timsort.md -->

## Resultado de estudio

| Exportación | Tipo | Propósito |
|-------------|------|-----------|
| `timSortInfo(values: i32[])` | Función | Devuelve un snapshot independiente `SortInfo` y métricas de la operación |
| `SortInfo` | Interfaz de datos | Contiene los arrays original y ordenado, el recuento de comparaciones y el recuento de intercambios |

`SortInfo` expone `originalValues`, `sortedValues`, `comparisonCount` y `swapCount`. Las ordenaciones sin comparación devuelven cero comparaciones y cero intercambios porque no comparan valores ni intercambian elementos del array. El array de entrada permanece sin cambios.
