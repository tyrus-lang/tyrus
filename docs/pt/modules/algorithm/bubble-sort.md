---
title: bubbleSort
description: "Bubble sort em tyrus:algorithm."
---

# bubbleSort

`bubbleSort(values)` retorna uma cópia crescente trocando inversões adjacentes. É principalmente didático.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) no pior caso, O(n) no melhor |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
