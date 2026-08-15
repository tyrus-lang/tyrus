---
title: minCostMaxFlow
description: "Flujo máximo de coste mínimo en tyrus:algorithm."
---

# minCostMaxFlow

`minCostMaxFlow(edges, vertexCount, source, sink)` aumenta caminos residuales con costes y devuelve el flujo y el coste totales.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `minCostMaxFlow(edges: [usize, usize, i32, i32][], vertexCount: usize, source: usize, sink: usize)` | `[i32, i32]` | O(FVE) |

```tyrus
import { minCostMaxFlow } from "tyrus:algorithm";

const result: [i32, i32] = minCostMaxFlow([[0, 1, 2, 3]], 2, 0, 1);
console.log(result[0], result[1]); // 2 6
```

## Resultado de estudio

<!-- @include: ../../../.fragments/modules/algorithm/min-cost-max-flow/study-result.md -->
