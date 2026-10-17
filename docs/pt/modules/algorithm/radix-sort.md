---
title: radixSort
description: "Radix sort em tyrus:algorithm."
---

# radixSort

`radixSort(values)` retorna uma cópia crescente de valores `i32` com quatro passadas estáveis de bytes menos significativos.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `radixSort(values: i32[])` | `i32[]` | O(4n) de tempo, O(n) de memória |

<!-- @include: ../../../.fragments/modules/algorithm/radix-sort/radixsort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `radixSortInfo(values: i32[])` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
