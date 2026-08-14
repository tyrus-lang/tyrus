---
title: radixSort
description: "Radix sort en tyrus:algorithm."
---

# radixSort

`radixSort(values)` devuelve una copia creciente de valores `i32` mediante cuatro pasadas estables de bytes menos significativos.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `radixSort(values: i32[])` | `i32[]` | O(4n) de tiempo, O(n) de memoria |

```tyrus
import { radixSort } from "tyrus:algorithm";
const sorted: i32[] = radixSort([100, -2, 7, 0]);
console.log(sorted[0], sorted[3]);
console.log("assert:", -2, 100);
```
