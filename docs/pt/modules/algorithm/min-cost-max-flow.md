---
title: minCostMaxFlow
description: "Fluxo máximo de custo mínimo em tyrus:algorithm."
---

# minCostMaxFlow

`minCostMaxFlow(edges, vertexCount, source, sink)` aumenta caminhos residuais com custos e retorna o fluxo e o custo totais.

| Assinatura | Retorno | Complexidade |
|------------|---------|--------------|
| `minCostMaxFlow(edges: [usize, usize, i32, i32][], vertexCount: usize, source: usize, sink: usize)` | `[i32, i32]` | O(FVE) |

```tyrus
import { minCostMaxFlow } from "tyrus:algorithm";

const result: [i32, i32] = minCostMaxFlow([[0, 1, 2, 3]], 2, 0, 1);
console.log(result[0], result[1]); // 2 6
```

## Resultado de estudo

<!-- @include: ../../../.fragments/modules/algorithm/min-cost-max-flow/study-result.md -->
