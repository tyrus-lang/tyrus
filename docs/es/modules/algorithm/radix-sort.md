---
title: radixSort
description: "Radix sort en tyrus:algorithm."
---

# radixSort

`radixSort(values)` devuelve una copia creciente de valores `i32` mediante cuatro pasadas estables de bytes menos significativos.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `radixSort(values: i32[])` | `i32[]` | O(4n) de tiempo, O(n) de memoria |

<!-- @include: ../../../.fragments/modules/algorithm/radix-sort/radixsort.md -->

## Resultado de estudio

| Exportación | Tipo | Propósito |
|-------------|------|-----------|
| `radixSortInfo(values: i32[])` | Función | Devuelve un snapshot independiente `SortInfo` y métricas de la operación |
| `SortInfo` | Interfaz de datos | Contiene los arrays original y ordenado, el recuento de comparaciones y el recuento de intercambios |

`SortInfo` expone `originalValues`, `sortedValues`, `comparisonCount` y `swapCount`. Las ordenaciones sin comparación devuelven cero comparaciones y cero intercambios porque no comparan valores ni intercambian elementos del array. El array de entrada permanece sin cambios.
