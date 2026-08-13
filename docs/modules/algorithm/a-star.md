---
title: aStar
description: "Heuristic shortest-path search from tyrus:algorithm."
---

# aStar

`aStar(graph, start, end, heuristic)` searches for a shortest path using one `i32` heuristic value per vertex. An admissible heuristic preserves optimality; the input may be an adjacency list or `Graph<N, i32>`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `aStar(adj: [usize, i32][][], start: usize, end: usize, heuristic: i32[])` | `[usize[], i32]?` | O((V + E) log V) |

```tyrus
import { aStar } from "tyrus:algorithm";

const result: [usize[], i32]? = aStar([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []], 0, 3, [3, 1, 1, 0]);
if (result) { console.log(result[1]); } // 3
```
