---
title: bucketSort
description: "Bucket sort em tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distribui um `i32[]` em buckets proporcionais ao intervalo e ordena cada bucket antes de concatená-los.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) esperado, O(n²) no pior caso |

<!-- @include: ../../../.fragments/modules/algorithm/bucket-sort/bucketsort.md -->

## Resultado de estudo

| Exportação | Tipo | Finalidade |
|------------|------|------------|
| `bucketSortInfo(values: i32[])` | Função | Retorna um snapshot independente `SortInfo` e métricas da operação |
| `SortInfo` | Interface de dados | Mantém os arrays original e ordenado, a contagem de comparações e a contagem de trocas |

`SortInfo` expõe `originalValues`, `sortedValues`, `comparisonCount` e `swapCount`. Ordenações sem comparação retornam zero comparações e zero trocas, pois não comparam valores nem trocam elementos do array. O array de entrada permanece inalterado.
