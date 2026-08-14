---
title: radixSort
description: "Radix sort from tyrus:algorithm."
---

# radixSort

`radixSort(values)` returns an ascending copy of signed `i32` values using four stable least-significant-byte passes.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `radixSort(values: i32[])` | `i32[]` | O(4n) time, O(n) memory |

```tyrus
import { radixSort } from "tyrus:algorithm";
const sorted: i32[] = radixSort([100, -2, 7, 0]);
console.log(sorted[0], sorted[3]);
console.log("assert:", -2, 100);
```
