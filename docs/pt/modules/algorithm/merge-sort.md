---
title: mergeSort
description: "Merge sort estável em tyrus:algorithm."
---

# mergeSort

`mergeSort(values)` retorna uma cópia crescente estável de `i32[]`.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `mergeSort(values: i32[])` | `i32[]` | O(n log n) de tempo, O(n) de memória |

```tyrus
import { mergeSort } from "tyrus:algorithm";
const sorted: i32[] = mergeSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
