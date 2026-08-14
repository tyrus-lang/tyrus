---
title: radixSort
description: "Radix sort em tyrus:algorithm."
---

# radixSort

`radixSort(values)` retorna uma cópia crescente de valores `i32` com quatro passadas estáveis de bytes menos significativos.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `radixSort(values: i32[])` | `i32[]` | O(4n) de tempo, O(n) de memória |

```tyrus
import { radixSort } from "tyrus:algorithm";
const sorted: i32[] = radixSort([100, -2, 7, 0]);
console.log(sorted[0], sorted[3]);
console.log("assert:", -2, 100);
```
