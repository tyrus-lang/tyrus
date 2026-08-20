---
title: minCut
description: "Minimum cut from tyrus:algorithm."
---

# minCut

`minCut(capacity, source, sink)` computes a maximum flow and returns its value plus the capacity edges crossing the corresponding minimum cut.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `minCut(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize][]]` | O(V²E) |

```tyrus
import { minCut } from "tyrus:algorithm";

const result: [i32, [usize, usize][]] = minCut([[0, 2], [0, 0]], 0, 1);
console.log(result[0], result[1].length); // 2 1
```

## Study result

<!-- @include: ../../.fragments/modules/algorithm/min-cut/study-result.md -->
