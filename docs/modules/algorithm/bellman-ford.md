---
title: Bellman-Ford
description: "Bellman-Ford shortest paths from tyrus:algorithm."
---

# Bellman-Ford

`bellmanFord(graph, start)` returns distances and predecessor vertices and supports negative edge weights. A negative cycle throws `AlgorithmError` with code `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | O(VE) time, O(V) memory |

```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const graph: [usize, i32][][] = [[[1, 2]], [[2, -1]], []];
    const result = bellmanFord(graph, 0);
    console.log(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    console.log(error.code);
}
```

## Study result

`bellmanFordInfo` returns every pass and relaxation metric and reports a reachable negative cycle as data, including the first edge that still permits relaxation.

<!-- @include: ../../.fragments/modules/algorithm/bellman-ford/study-result.md -->
