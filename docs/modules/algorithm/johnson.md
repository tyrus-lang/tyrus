---
title: Johnson
description: "Sparse all-pairs shortest paths from tyrus:algorithm."
---

# Johnson

`johnson(graph)` computes all-pairs shortest paths for sparse weighted graphs by combining reweighting with Dijkstra. A negative cycle throws `AlgorithmError`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `johnson(adj: [usize, i32][][])` | `(i32?)[][]` | O(VE + V(V + E) log V) |

```tyrus
import { johnson } from "tyrus:algorithm";

const distances = johnson([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []]);
console.log(distances[0][3] ?? -1); // 3
```

## Study result

`johnsonInfo` returns the all-pairs distance matrix together with reweighting, initial Bellman-Ford relaxation, and Dijkstra-execution counts.

<!-- @include: ../../.fragments/modules/algorithm/johnson/study-result.md -->
