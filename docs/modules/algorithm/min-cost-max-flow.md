---
title: minCostMaxFlow
description: "Minimum-cost maximum-flow from tyrus:algorithm."
---

# minCostMaxFlow

`minCostMaxFlow(edges, vertexCount, source, sink)` augments residual paths with costs and returns total flow and total cost.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `minCostMaxFlow(edges: [usize, usize, i32, i32][], vertexCount: usize, source: usize, sink: usize)` | `[i32, i32]` | O(FVE) |

```tyrus
import { minCostMaxFlow } from "tyrus:algorithm";

const result: [i32, i32] = minCostMaxFlow([[0, 1, 2, 3]], 2, 0, 1);
console.log(result[0], result[1]); // 2 6
```

## Study result

<!-- @include: ../../.fragments/modules/algorithm/min-cost-max-flow/study-result.md -->
