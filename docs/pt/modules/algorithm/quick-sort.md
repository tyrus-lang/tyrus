---
title: quickSort
description: "Quick sort em tyrus:algorithm."
---

# quickSort

`quickSort(values)` retorna uma cópia crescente usando particionamento. É instável e tem desempenho médio O(n log n).

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `quickSort(values: i32[])` | `i32[]` | O(n log n) médio, O(n²) no pior caso |

```tyrus
import { quickSort } from "tyrus:algorithm";
const sorted: i32[] = quickSort([4, 1, 3, 2]);
console.log(sorted[1], sorted[2]);
console.log("assert:", 2, 3);
```
