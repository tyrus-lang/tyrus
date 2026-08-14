---
title: selectionSort
description: "Selection sort en tyrus:algorithm."
---

# selectionSort

`selectionSort(values)` devuelve una copia creciente eligiendo repetidamente el menor valor restante.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `selectionSort(values: i32[])` | `i32[]` | O(n²), O(1) de memoria auxiliar |

```tyrus
import { selectionSort } from "tyrus:algorithm";
const sorted: i32[] = selectionSort([4, 2, 3, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
