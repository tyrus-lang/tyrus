---
title: shakerSort
description: "Bubble sort bidireccional en tyrus:algorithm."
---

# shakerSort

`shakerSort(values)` devuelve una copia creciente mediante pasadas bubble alternadas hacia delante y hacia atrás.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `shakerSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n) en el mejor |

```tyrus
import { shakerSort } from "tyrus:algorithm";
const sorted: i32[] = shakerSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
