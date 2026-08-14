---
title: edmondsKarp
description: "Edmonds-Karp maximum flow from tyrus:algorithm."
---

# edmondsKarp

`edmondsKarp(capacity, source, sink)` computes maximum flow in a capacity matrix and returns the value plus positive flow edges.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `edmondsKarp(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(VE²) |

```tyrus
import { edmondsKarp } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = edmondsKarp([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```
