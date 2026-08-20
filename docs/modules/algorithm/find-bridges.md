---
title: findBridges
description: "Bridge detection from tyrus:algorithm."
---

# findBridges

`findBridges(graph)` returns every undirected edge whose removal increases the number of connected components. It accepts an adjacency list or `Graph<N, W>`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `findBridges(graph: usize[][])` | `[usize, usize][]` | O(V + E) |
| `findBridges(graph: Graph<N, W>)` | `[usize, usize][]` | O(V + E) |

The adjacency list is interpreted as undirected and should contain symmetric entries. Each result is a pair of vertex indices.

## Example

```tyrus
import { findBridges } from "tyrus:algorithm";

const bridges: [usize, usize][] = findBridges([[1, 2], [0, 2, 3], [0, 1], [1]]);
print(bridges.length); // 1
```

## Study result

<!-- @include: ../../.fragments/modules/algorithm/connectivity-info.md -->
