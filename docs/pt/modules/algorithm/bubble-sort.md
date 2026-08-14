---
title: Bubble sort
description: "Bubble Sort direto e um resultado de estudo imutável com métricas determinísticas."
---

# Bubble sort

O módulo oferece duas funções importadas. `bubbleSort(values)` retorna uma cópia crescente para uso direto, enquanto `bubbleSortInfo(values)` retorna snapshots imutáveis da entrada e da saída e contadores semânticos para estudar o algoritmo. Nenhuma função altera o array de entrada.

## Execução direta

| Assinatura | Retorno | Complexidade |
|------------|---------|--------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) no pior caso e no caso médio, O(n) no melhor caso |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]); // 1 4
```

## Resultado de estudo

| Export | Tipo | Finalidade |
|--------|------|------------|
| `bubbleSortInfo(values: i32[])` | Função | Retorna um `BubbleSortInfo` sem alterar `values` |
| `SortInfo` | Interface de dados | Campos somente leitura comuns aos resultados de estudo de ordenação |
| `BubbleSortInfo` | Interface de dados que estende `SortInfo` | Adiciona a contagem de passagens do Bubble Sort |
| `SortInfoMethods` | Interface de comportamento | Adiciona `original()`, `sorted()`, `comparisons()` e `swaps()` |
| `BubbleSortInfoMethods` | Interface de comportamento | Adiciona `passes()` |

As interfaces de dados expõem os campos somente leitura `originalValues`, `sortedValues`, `comparisonCount`, `swapCount` e, em `BubbleSortInfo`, `passCount`. Os arrays são snapshots somente leitura alocados independentemente da entrada. Importe a interface de resultado e cada interface de comportamento `at` cujos métodos o arquivo chamar.

<!-- @include: ../../../.fragments/modules/algorithm/bubble-sort/study-result.md -->

## Definições das métricas

- `comparisonCount` incrementa uma vez para cada par adjacente avaliado pelo laço interno.
- `swapCount` incrementa uma vez quando uma comparação adjacente troca dois valores.
- `passCount` incrementa após cada percurso concluído pelo prefixo ainda não ordenado, incluindo o percurso final que não faz troca e encerra antecipadamente.
- Entradas vazias ou com um elemento executam zero comparações, trocas e passagens.

O Bubble Sort é estável porque valores iguais nunca são trocados. A variante instrumentada tem o mesmo tempo O(n²) no pior caso e O(n) no melhor caso da função direta, além de O(n) de armazenamento no resultado para os snapshots original e ordenado. Características estáticas como estabilidade e complexidade permanecem nesta documentação em vez de serem repetidas em cada resultado. A API atual aceita intencionalmente apenas `i32[]`.

