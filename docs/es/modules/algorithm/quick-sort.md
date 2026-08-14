---
title: quickSort
description: "Quick sort en tyrus:algorithm."
---

# quickSort

`quickSort(values)` devuelve una copia creciente mediante particionamiento. Es inestable y tiene rendimiento medio O(n log n).

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `quickSort(values: i32[])` | `i32[]` | O(n log n) medio, O(n²) en el peor caso |

```tyrus
import { quickSort } from "tyrus:algorithm";
const sorted: i32[] = quickSort([4, 1, 3, 2]);
console.log(sorted[1], sorted[2]);
console.log("assert:", 2, 3);
```
