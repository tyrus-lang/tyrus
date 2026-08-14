---
title: bucketSort
description: "Bucket sort en tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distribuye un `i32[]` en buckets proporcionales al intervalo y ordena cada bucket antes de concatenarlos.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) esperado, O(n²) en el peor caso |

```tyrus
import { bucketSort } from "tyrus:algorithm";
const sorted: i32[] = bucketSort([8, 2, 5, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 8);
```
