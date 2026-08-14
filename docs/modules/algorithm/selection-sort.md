---
title: selectionSort
description: "Selection sort from tyrus:algorithm."
---

# selectionSort

`selectionSort(values)` returns an ascending copy by repeatedly selecting the smallest remaining value.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `selectionSort(values: i32[])` | `i32[]` | O(n²) time, O(1) auxiliary space |

```tyrus
import { selectionSort } from "tyrus:algorithm";
const sorted: i32[] = selectionSort([4, 2, 3, 1]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
