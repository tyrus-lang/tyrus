---
title: countingSort
description: "Counting sort en tyrus:algorithm."
---

# countingSort

`countingSort(values, maxValue)` devuelve una copia creciente de enteros no negativos en el intervalo inclusivo `0..maxValue`.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `countingSort(values: i32[], maxValue: i32)` | `i32[]` | O(n + maxValue) de tiempo y memoria |

```tyrus
import { countingSort } from "tyrus:algorithm";
const sorted: i32[] = countingSort([3, 1, 2, 1], 3);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 3);
```
