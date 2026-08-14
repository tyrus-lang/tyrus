---
title: prim
description: "Prim minimum spanning forest from tyrus:algorithm."
---

# prim

`prim(adjacency, origin)` grows a minimum spanning tree from `origin` with a priority queue. For disconnected inputs it returns the component reachable from `origin`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `prim(adjacency: [usize, i32][][], origin: usize)` | `[usize, usize, i32][]` | O((V + E) log V) |

```tyrus
import { prim } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = prim([[[1, 2]], [[0, 2], [2, 1]], [[0, 2], [1, 1]]], 0);
console.log(tree.length); // 2
```
