---
title: pushRelabel
description: "Flujo máximo push-relabel en tyrus:algorithm."
---

# pushRelabel

`pushRelabel(capacity, source, sink)` calcula el flujo máximo usando alturas de vértices y flujo excedente.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `pushRelabel(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(V²E) |

```tyrus
import { pushRelabel } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = pushRelabel([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```

## Resultado de estudio

<!-- @include: ../../../.fragments/modules/algorithm/push-relabel/study-result.md -->
