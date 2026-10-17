---
title: bucketSort
description: "Bucket sort en tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distribuye un `i32[]` en buckets proporcionales al intervalo y ordena cada bucket antes de concatenarlos.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) esperado, O(n²) en el peor caso |

<!-- @include: ../../../.fragments/modules/algorithm/bucket-sort/bucketsort.md -->

## Resultado de estudio

| Exportación | Tipo | Propósito |
|-------------|------|-----------|
| `bucketSortInfo(values: i32[])` | Función | Devuelve un snapshot independiente `SortInfo` y métricas de la operación |
| `SortInfo` | Interfaz de datos | Contiene los arrays original y ordenado, el recuento de comparaciones y el recuento de intercambios |

`SortInfo` expone `originalValues`, `sortedValues`, `comparisonCount` y `swapCount`. Las ordenaciones sin comparación devuelven cero comparaciones y cero intercambios porque no comparan valores ni intercambian elementos del array. El array de entrada permanece sin cambios.
