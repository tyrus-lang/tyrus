---
title: bellmanFord
description: "Bellman-Ford shortest paths from tyrus:algorithm."
---

# bellmanFord

`bellmanFord(graph, start)` returns distances and predecessor vertices and supports negative edge weights. A negative cycle throws `AlgorithmError` with code `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | O(VE) time, O(V) memory |

```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const result = bellmanFord([[[1, 2]], [[2, -1]], []], 0);
    console.log(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    console.log(error.code);
}
```
