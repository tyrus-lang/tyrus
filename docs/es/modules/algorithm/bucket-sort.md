---
title: bucketSort
description: "Bucket sort en tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distribuye un `i32[]` en buckets proporcionales al intervalo y ordena cada bucket antes de concatenarlos.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) esperado, O(n²) en el peor caso |

<!-- @include: ../../../.fragments/modules/algorithm/bucket-sort/bucketsort.md -->
