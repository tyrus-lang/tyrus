---
title: timSort
description: "Ordenación híbrida por comparación en tyrus:algorithm."
---

# timSort

`timSort(values)` devuelve una copia creciente usando una ordenación híbrida optimizada.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) en el peor caso |

```tyrus
import { timSort } from "tyrus:algorithm";
const sorted: i32[] = timSort([5, 1, 4, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 5);
```
