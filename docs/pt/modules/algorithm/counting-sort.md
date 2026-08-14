---
title: countingSort
description: "Counting sort em tyrus:algorithm."
---

# countingSort

`countingSort(values, maxValue)` retorna uma cópia crescente de inteiros não negativos no intervalo inclusivo `0..maxValue`.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `countingSort(values: i32[], maxValue: i32)` | `i32[]` | O(n + maxValue) de tempo e memória |

```tyrus
import { countingSort } from "tyrus:algorithm";
const sorted: i32[] = countingSort([3, 1, 2, 1], 3);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 3);
```
