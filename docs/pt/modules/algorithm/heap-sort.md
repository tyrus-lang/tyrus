---
title: heapSort
description: "Heap sort in-place em tyrus:algorithm."
---

# heapSort

`heapSort(values)` retorna uma cópia crescente produzida com um heap binário.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `heapSort(values: i32[])` | `i32[]` | O(n log n), O(1) de memória auxiliar |

```tyrus
import { heapSort } from "tyrus:algorithm";
const sorted: i32[] = heapSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
