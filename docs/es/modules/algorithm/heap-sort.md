---
title: heapSort
description: "Heap sort in-place en tyrus:algorithm."
---

# heapSort

`heapSort(values)` devuelve una copia creciente producida con un heap binario.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `heapSort(values: i32[])` | `i32[]` | O(n log n), O(1) de memoria auxiliar |

```tyrus
import { heapSort } from "tyrus:algorithm";
const sorted: i32[] = heapSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
