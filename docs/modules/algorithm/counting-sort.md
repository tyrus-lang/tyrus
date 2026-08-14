---
title: countingSort
description: "Counting sort from tyrus:algorithm."
---

# countingSort

`countingSort(values, maxValue)` returns an ascending copy of non-negative integers in the inclusive range `0..maxValue`. Values outside that range are returned unchanged.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `countingSort(values: i32[], maxValue: i32)` | `i32[]` | O(n + maxValue) time and memory |

```tyrus
import { countingSort } from "tyrus:algorithm";
const sorted: i32[] = countingSort([3, 1, 2, 1], 3);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 3);
```
