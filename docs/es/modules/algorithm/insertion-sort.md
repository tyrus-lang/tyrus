---
title: insertionSort
description: "Insertion sort en tyrus:algorithm."
---

# insertionSort

`insertionSort(values)` devuelve una copia creciente insertando cada valor en el prefijo ya ordenado. Es útil para arrays pequeños o casi ordenados.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `insertionSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n) en el mejor |

```tyrus
import { insertionSort } from "tyrus:algorithm";
const sorted: i32[] = insertionSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
