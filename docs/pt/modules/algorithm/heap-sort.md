---
title: heapSort
description: "Heap sort in-place em tyrus:algorithm."
---

# heapSort

`heapSort(values)` retorna uma cópia crescente produzida com um heap binário.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `heapSort(values: i32[])` | `i32[]` | O(n log n), O(1) de memória auxiliar |

<!-- @include: ../../../.fragments/modules/algorithm/heap-sort/heapsort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `heapSortInfo(values: i32[])` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
