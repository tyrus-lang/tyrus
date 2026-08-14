---
title: fleuryEulerian
description: "Fleury Eulerian traversal from tyrus:algorithm."
---

# fleuryEulerian

`fleuryEulerian(graph)` returns a path that uses every edge exactly once, choosing non-bridges while alternatives exist. It accepts an undirected adjacency list or `Graph<N, W>` and returns absence when no Eulerian path exists.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `fleuryEulerian(graph: usize[][])` | `usize[]?` | O(E(V + E)) |
| `fleuryEulerian(graph: Graph<N, W>)` | `usize[]?` | O(E(V + E)) |

The adjacency list represents an undirected graph with symmetric entries. A successful path has `E + 1` vertices.

## Example

```tyrus
import { fleuryEulerian } from "tyrus:algorithm";

const path: usize[]? = fleuryEulerian([[1, 2], [0, 2], [0, 1]]);
if (path) {
    console.log(path.length);
    console.log("assert:", 4);
}
```
