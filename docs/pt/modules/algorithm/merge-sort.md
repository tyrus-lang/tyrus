---
title: mergeSort
description: "Merge sort estável em tyrus:algorithm."
---

# mergeSort

`mergeSort(values)` retorna uma cópia crescente estável de `i32[]`.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `mergeSort(values: i32[])` | `i32[]` | O(n log n) de tempo, O(n) de memória |

<!-- @include: ../../../.fragments/modules/algorithm/merge-sort/mergesort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `mergeSortInfo(values: i32[])` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
