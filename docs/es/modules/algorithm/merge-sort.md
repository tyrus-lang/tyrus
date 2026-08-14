---
title: mergeSort
description: "Merge sort estable en tyrus:algorithm."
---

# mergeSort

`mergeSort(values)` devuelve una copia creciente estable de `i32[]`.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `mergeSort(values: i32[])` | `i32[]` | O(n log n) de tiempo, O(n) de memoria |

```tyrus
import { mergeSort } from "tyrus:algorithm";
const sorted: i32[] = mergeSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
