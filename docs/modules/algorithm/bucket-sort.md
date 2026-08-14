---
title: bucketSort
description: "Bucket sort from tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distributes an `i32[]` across range-proportional buckets and sorts each bucket before concatenation.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) expected, O(n²) worst case |

```tyrus
import { bucketSort } from "tyrus:algorithm";
const sorted: i32[] = bucketSort([8, 2, 5, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 8);
```
