---
title: dinic
description: "Flujo máximo de Dinic en tyrus:algorithm."
---

# dinic

`dinic(capacity, source, sink)` calcula el flujo máximo usando grafos de niveles y flujos bloqueantes.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `dinic(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(V²E) |

```tyrus
import { dinic } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = dinic([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```

## Resultado de estudio

<!-- @include: ../../../.fragments/modules/algorithm/dinic/study-result.md -->
