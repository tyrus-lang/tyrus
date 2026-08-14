---
title: selectionSort
description: "Selection sort em tyrus:algorithm."
---

# selectionSort

`selectionSort(values)` retorna uma cópia crescente escolhendo repetidamente o menor valor restante.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `selectionSort(values: i32[])` | `i32[]` | O(n²), O(1) de memória auxiliar |

```tyrus
import { selectionSort } from "tyrus:algorithm";
const sorted: i32[] = selectionSort([4, 2, 3, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
