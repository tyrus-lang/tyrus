---
title: bubbleSort
description: "Bubble sort en tyrus:algorithm."
---

# bubbleSort

`bubbleSort(values)` devuelve una copia creciente intercambiando inversiones adyacentes. Es principalmente educativo.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) en el peor caso, O(n) en el mejor |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
