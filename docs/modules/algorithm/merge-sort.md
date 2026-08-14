---
title: mergeSort
description: "Stable merge sort from tyrus:algorithm."
---

# mergeSort

`mergeSort(values)` returns a stable ascending copy of an `i32[]`. Equal values retain their input order when used with richer values through a future comparator-aware API.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `mergeSort(values: i32[])` | `i32[]` | O(n log n) time, O(n) memory |

```tyrus
import { mergeSort } from "tyrus:algorithm";
const sorted: i32[] = mergeSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
