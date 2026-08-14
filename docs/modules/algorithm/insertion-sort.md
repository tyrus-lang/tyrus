---
title: insertionSort
description: "Insertion sort from tyrus:algorithm."
---

# insertionSort

`insertionSort(values)` returns an ascending copy by inserting each value into the already sorted prefix. It is useful for small or nearly sorted arrays.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `insertionSort(values: i32[])` | `i32[]` | O(n²) worst case, O(n) best case |

```tyrus
import { insertionSort } from "tyrus:algorithm";
const sorted: i32[] = insertionSort([3, 1, 2]);
console.log(sorted[0], sorted[2]);
console.log("assert:", 1, 3);
```
