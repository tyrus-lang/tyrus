---
title: shellSort
description: "Shell sort em tyrus:algorithm."
---

# shellSort

`shellSort(values)` retorna uma cópia crescente usando passadas de insertion sort com gaps.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `shellSort(values: i32[])` | `i32[]` | O(n²) no pior caso, O(n log n) típico |

```tyrus
import { shellSort } from "tyrus:algorithm";
const sorted: i32[] = shellSort([9, 2, 6, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 9);
```
