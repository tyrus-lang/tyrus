---
title: countingSort
description: "Counting sort em tyrus:algorithm."
---

# countingSort

`countingSort(values, maxValue)` retorna uma cópia crescente de inteiros não negativos no intervalo inclusivo `0..maxValue`.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `countingSort(values: i32[], maxValue: i32)` | `i32[]` | O(n + maxValue) de tempo e memória |

<!-- @include: ../../../.fragments/modules/algorithm/counting-sort/countingsort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `countingSortInfo(values: i32[], maxValue: i32)` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
