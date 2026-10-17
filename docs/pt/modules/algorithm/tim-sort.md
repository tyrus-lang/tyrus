---
title: timSort
description: "Ordenação híbrida por comparação em tyrus:algorithm."
---

# timSort

`timSort(values)` retorna uma cópia crescente usando uma ordenação híbrida otimizada.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) no pior caso |

<!-- @include: ../../../.fragments/modules/algorithm/tim-sort/timsort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `timSortInfo(values: i32[])` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
