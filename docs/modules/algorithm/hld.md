---
title: heavyLightDecomposition
description: "Heavy-light decomposition of trees from tyrus:algorithm."
---

# heavyLightDecomposition

`heavyLightDecomposition(adj: usize[][], root: usize): Hld` builds a heavy-light decomposition over the undirected tree described by the adjacency list `adj`, where `adj[v]` holds the neighbors of vertex `v` and `root` anchors every query. The returned `Hld` is an owned handle of `tyrus:algorithm`; it exposes `queryPath(u, v)`, which returns the contiguous `[l, r]` ranges (in `position` order) whose union covers the tree path `u → v` in O(log n) — ready to feed a segment tree for path queries.

## Construction

| Syntax | Description |
|--------|-------------|
| `heavyLightDecomposition(adj: usize[][], root: usize)` | Decompose the tree `adj` into heavy chains, rooted at `root` |

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `queryPath` | `(u: usize, v: usize)` | `[usize, usize][]` | Chain ranges whose union covers the tree path `u → v` |
| `position` | `(v: usize)` | `usize` | Chain-linear position of vertex `v` |
| `head` | `(v: usize)` | `usize` | Topmost vertex of the heavy chain containing `v` |

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| construction | O(n) — one DFS plus chain assignment |
| `queryPath` | O(log n) — at most O(log n) chain ranges |
| `position`, `head` | O(1) |
| memory | O(n) |

## Examples

### balanced tree

```tyrus
import { heavyLightDecomposition } from "tyrus:algorithm";

const adj: usize[][] = [[1, 2], [0, 3, 4], [0, 5, 6], [1], [1], [2], [2]];
const hld = heavyLightDecomposition(adj, 0);

console.log(hld.queryPath(3, 4));  // [[3, 3], [1, 2]]
console.log(hld.queryPath(5, 4));  // [[4, 5], [3, 3], [0, 1]]
console.log(hld.position(3));  // 2
console.log(hld.head(3));  // 0
```

### deep path

```tyrus
import { heavyLightDecomposition } from "tyrus:algorithm";

const path: usize[][] = [[1], [0, 2], [1, 3], [2, 4], [3, 5], [4, 6], [5, 7], [6, 8], [7, 9], [8]];
const hld = heavyLightDecomposition(path, 0);

console.log(hld.queryPath(9, 1));  // [[1, 9]]
console.log(hld.queryPath(0, 9));  // [[0, 9]]
```

### single vertex

```tyrus
import { heavyLightDecomposition } from "tyrus:algorithm";

const single: usize[][] = [[]];
const hld = heavyLightDecomposition(single, 0);

console.log(hld.queryPath(0, 0));  // [[0, 0]]
```

### namespace import

```tyrus
import * as alg from "tyrus:algorithm";

const hld = alg.heavyLightDecomposition([[1], [0, 2], [1]], 0);
console.log(hld.queryPath(1, 2));  // [[1, 2]]
```
