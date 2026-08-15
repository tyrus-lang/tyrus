---
title: pushRelabel
description: "Fluxo máximo push-relabel em tyrus:algorithm."
---

# pushRelabel

`pushRelabel(capacity, source, sink)` calcula o fluxo máximo usando alturas de vértices e fluxo excedente.

| Assinatura | Retorno | Complexidade |
|------------|---------|--------------|
| `pushRelabel(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(V²E) |

```tyrus
import { pushRelabel } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = pushRelabel([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```

## Resultado de estudo

<!-- @include: ../../../.fragments/modules/algorithm/push-relabel/study-result.md -->
