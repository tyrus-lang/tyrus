---
title: bubbleSort
description: "Bubble sort from tyrus:algorithm."
---

# bubbleSort

`bubbleSort(values)` returns an ascending copy by repeatedly exchanging adjacent inversions. It is primarily useful for teaching and small inputs.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) worst case, O(n) best case |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);
console.log("assert:", 1, 4);
```
