---
title: boruvka
description: "Boruvka minimum spanning forest from tyrus:algorithm."
---

# boruvka

`boruvka(edges, vertexCount)` repeatedly chooses the cheapest outgoing edge of every component. It returns a minimum spanning forest, including one tree for each connected component.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `boruvka(edges: [usize, usize, i32][], vertexCount: usize)` | `[usize, usize, i32][]` | O(E log V) |

```tyrus
import { boruvka } from "tyrus:algorithm";

const forest: [usize, usize, i32][] = boruvka([[0, 1, 3], [1, 2, 1]], 3);
console.log(forest.length); // 2
```
