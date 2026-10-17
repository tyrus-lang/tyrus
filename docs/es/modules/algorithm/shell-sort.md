---
title: shellSort
description: "Shell sort en tyrus:algorithm."
---

# shellSort

`shellSort(values)` devuelve una copia creciente usando pasadas de insertion sort con gaps.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `shellSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n log n) típico |

<!-- @include: ../../../.fragments/modules/algorithm/shell-sort/shellsort.md -->

## Resultado de estudio

| Exportación | Tipo | Propósito |
|-------------|------|-----------|
| `shellSortInfo(values: i32[])` | Función | Devuelve un snapshot independiente `SortInfo` y métricas de la operación |
| `SortInfo` | Interfaz de datos | Contiene los arrays original y ordenado, el recuento de comparaciones y el recuento de intercambios |

`SortInfo` expone `originalValues`, `sortedValues`, `comparisonCount` y `swapCount`. Las ordenaciones sin comparación devuelven cero comparaciones y cero intercambios porque no comparan valores ni intercambian elementos del array. El array de entrada permanece sin cambios.
