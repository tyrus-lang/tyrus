---
title: A*
description: "Heuristic shortest-path search from tyrus:algorithm."
---

# A*

`aStar(graph, start, end, heuristic)` searches for a shortest path using one `i32` heuristic value per vertex. An admissible heuristic preserves optimality; the input may be an adjacency list or `Graph<N, i32>`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `aStar(adj: [usize, i32][][], start: usize, end: usize, heuristic: i32[])` | `[usize[], i32]?` | O((V + E) log V) |

```tyrus
import { aStar } from "tyrus:algorithm";

const result: [usize[], i32]? = aStar([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []], 0, 3, [3, 1, 1, 0]);
if (result) { console.log(result[1]); } // 3
```

## Study result

`aStarInfo` exposes distances, predecessors, relaxations, heuristic evaluations, opened and closed vertices, and the final cost when the destination is reached.

<!-- @include: ../../.fragments/modules/algorithm/a-star/study-result.md -->
