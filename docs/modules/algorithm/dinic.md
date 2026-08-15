---
title: dinic
description: "Dinic maximum flow from tyrus:algorithm."
---

# dinic

`dinic(capacity, source, sink)` computes maximum flow with level graphs and blocking flows.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `dinic(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(V²E) |

```tyrus
import { dinic } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = dinic([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```

## Study result

<!-- @include: ../../.fragments/modules/algorithm/dinic/study-result.md -->
