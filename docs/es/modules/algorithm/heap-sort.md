---
title: heapSort
description: "Heap sort in-place en tyrus:algorithm."
---

# heapSort

`heapSort(values)` devuelve una copia creciente producida con un heap binario.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `heapSort(values: i32[])` | `i32[]` | O(n log n), O(1) de memoria auxiliar |

<!-- @include: ../../../.fragments/modules/algorithm/heap-sort/heapsort.md -->

## Resultado de estudio

| Exportación | Tipo | Propósito |
|-------------|------|-----------|
| `heapSortInfo(values: i32[])` | Función | Devuelve un snapshot independiente `SortInfo` y métricas de la operación |
| `SortInfo` | Interfaz de datos | Contiene los arrays original y ordenado, el recuento de comparaciones y el recuento de intercambios |

`SortInfo` expone `originalValues`, `sortedValues`, `comparisonCount` y `swapCount`. Las ordenaciones sin comparación devuelven cero comparaciones y cero intercambios porque no comparan valores ni intercambian elementos del array. El array de entrada permanece sin cambios.
