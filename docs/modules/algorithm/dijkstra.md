---
title: dijkstra
description: "Dijkstra shortest-path search from tyrus:algorithm."
---

# dijkstra

`dijkstra(graph, start, end)` returns `[path, distance]` or absence when the destination is unreachable. Edges must have non-negative `i32` weights; the input may be a weighted adjacency list or `Graph<N, i32>`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `dijkstra(adj: [usize, i32][][], start: usize, end: usize)` | `[usize[], i32]?` | O((V + E) log V) |
| `dijkstra(graph: Graph<N, i32>, start: usize, end: usize)` | `[usize[], i32]?` | O((V + E) log V) |

```tyrus
import { dijkstra } from "tyrus:algorithm";

const result: [usize[], i32]? = dijkstra([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []], 0, 3);
if (result) { console.log(result[0], result[1]); } // [0, 2, 3] 3
```
