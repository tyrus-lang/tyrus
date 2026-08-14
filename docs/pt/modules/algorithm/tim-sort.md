---
title: timSort
description: "Ordenação híbrida por comparação em tyrus:algorithm."
---

# timSort

`timSort(values)` retorna uma cópia crescente usando uma ordenação híbrida otimizada.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) no pior caso |

```tyrus
import { timSort } from "tyrus:algorithm";
const sorted: i32[] = timSort([5, 1, 4, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 5);
```
