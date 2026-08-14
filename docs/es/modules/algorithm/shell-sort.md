---
title: shellSort
description: "Shell sort en tyrus:algorithm."
---

# shellSort

`shellSort(values)` devuelve una copia creciente usando pasadas de insertion sort con gaps.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `shellSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n log n) típico |

```tyrus
import { shellSort } from "tyrus:algorithm";
const sorted: i32[] = shellSort([9, 2, 6, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 9);
```
