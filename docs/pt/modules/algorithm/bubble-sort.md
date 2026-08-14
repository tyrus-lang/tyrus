---
title: Bubble sort
description: "Execução direta e observável de bubble sort em tyrus:algorithm."
---

# Bubble sort

O módulo oferece duas APIs importadas. `bubbleSort(values)` retorna imediatamente uma cópia crescente, enquanto `BubbleSort(values)` cria uma execução observável para estudar cada comparação e troca entre elementos adjacentes. Nenhuma das APIs altera o array de entrada.

## Execução direta

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) no pior caso, O(n) no melhor |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);  // 1 4
```

## Execução observável

| Assinatura | Retorno | Descrição |
|-----------|---------|-------------|
| `BubbleSort(values: i32[])` | `BubbleSort` | Cria uma execução no estado inicial do array |
| `step()` | `boolean` | Executa exatamente uma comparação adjacente e informa se uma comparação ocorreu |
| `run()` | `i32[]` | Conclui a execução e retorna uma cópia do estado ordenado |
| `values()` | `i32[]` | Retorna uma cópia do estado atual do array |
| `done()` | `boolean` | Informa se a ordenação terminou |
| `left()` | `usize` | Índice esquerdo da comparação mais recente |
| `right()` | `usize` | Índice direito da comparação mais recente |
| `swapped()` | `boolean` | Informa se a comparação mais recente trocou os valores |
| `pass()` | `usize` | Passagem, iniciada em zero, da comparação mais recente |
| `comparisons()` | `usize` | Número de comparações desde a construção ou o reset |
| `swaps()` | `usize` | Número de trocas desde a construção ou o reset |
| `reset()` | `void` | Restaura a entrada original e limpa o progresso e os contadores |

`BubbleSort` deve ser importado explicitamente de `tyrus:algorithm`. A execução é liberada automaticamente quando seu binding sai do escopo.

<!-- @include: ../../../.fragments/modules/algorithm/bubble-sort/observable.md -->
