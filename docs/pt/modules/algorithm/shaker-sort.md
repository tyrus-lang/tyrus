---
title: shakerSort
description: "Bubble sort bidirecional em tyrus:algorithm."
---

# shakerSort

`shakerSort(values)` retorna uma cópia crescente usando passadas bubble alternadas para frente e para trás.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `shakerSort(values: i32[])` | `i32[]` | O(n²) no pior caso, O(n) no melhor |

```tyrus
import { shakerSort } from "tyrus:algorithm";
const sorted: i32[] = shakerSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
