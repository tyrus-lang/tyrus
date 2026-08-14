---
title: quickSort
description: "Quick sort from tyrus:algorithm."
---

# quickSort

`quickSort(values)` returns an ascending copy using partitioning. It is unstable and has average O(n log n) performance.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `quickSort(values: i32[])` | `i32[]` | O(n log n) average, O(n²) worst case |

```tyrus
import { quickSort } from "tyrus:algorithm";
const sorted: i32[] = quickSort([4, 1, 3, 2]);
console.log(sorted[1], sorted[2]);
console.log("assert:", 2, 3);
```
