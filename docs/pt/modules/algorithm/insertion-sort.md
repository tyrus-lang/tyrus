---
title: insertionSort
description: "Insertion sort em tyrus:algorithm."
---

# insertionSort

`insertionSort(values)` retorna uma cópia crescente inserindo cada valor no prefixo já ordenado. É útil para arrays pequenos ou quase ordenados.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `insertionSort(values: i32[])` | `i32[]` | O(n²) no pior caso, O(n) no melhor |

```tyrus
import { insertionSort } from "tyrus:algorithm";
const sorted: i32[] = insertionSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
