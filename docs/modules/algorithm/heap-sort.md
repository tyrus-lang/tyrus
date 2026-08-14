---
title: heapSort
description: "In-place heap sort from tyrus:algorithm."
---

# heapSort

`heapSort(values)` returns an ascending copy produced with a binary heap. The native operation uses constant auxiliary algorithmic space apart from the returned array.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `heapSort(values: i32[])` | `i32[]` | O(n log n) time, O(1) auxiliary space |

```tyrus
import { heapSort } from "tyrus:algorithm";
const sorted: i32[] = heapSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
