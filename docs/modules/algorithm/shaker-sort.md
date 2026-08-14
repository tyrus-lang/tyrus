---
title: shakerSort
description: "Bidirectional bubble sort from tyrus:algorithm."
---

# shakerSort

`shakerSort(values)` returns an ascending copy using alternating forward and backward bubble passes.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `shakerSort(values: i32[])` | `i32[]` | O(n²) worst case, O(n) best case |

```tyrus
import { shakerSort } from "tyrus:algorithm";
const sorted: i32[] = shakerSort([4, 1, 3, 2]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
