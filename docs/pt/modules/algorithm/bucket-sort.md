---
title: bucketSort
description: "Bucket sort em tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distribui um `i32[]` em buckets proporcionais ao intervalo e ordena cada bucket antes de concatená-los.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) esperado, O(n²) no pior caso |

```tyrus
import { bucketSort } from "tyrus:algorithm";
const sorted: i32[] = bucketSort([8, 2, 5, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 8);
```
