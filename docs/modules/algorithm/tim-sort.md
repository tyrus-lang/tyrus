---
title: timSort
description: "Hybrid comparison sort from tyrus:algorithm."
---

# timSort

`timSort(values)` returns an ascending copy using the standard library's optimized hybrid comparison sort, combining run detection and insertion/merge techniques.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) worst case |

```tyrus
import { timSort } from "tyrus:algorithm";
const sorted: i32[] = timSort([5, 1, 4, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 5);
```
