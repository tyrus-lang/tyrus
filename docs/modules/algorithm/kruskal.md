---
title: kruskal
description: "Kruskal minimum spanning forest from tyrus:algorithm."
---

# kruskal

`kruskal(edges, vertexCount)` sorts weighted edges and selects each edge that joins two disjoint components. It returns an edge list and supports disconnected inputs by returning a minimum spanning forest.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `kruskal(edges: [usize, usize, i32][], vertexCount: usize)` | `[usize, usize, i32][]` | O(E log E) |

```tyrus
import { kruskal } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = kruskal([[0, 1, 4], [0, 2, 2], [1, 2, 1]], 3);
console.log(tree.length); // 2
```
