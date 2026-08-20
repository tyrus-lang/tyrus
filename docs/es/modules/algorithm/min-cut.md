---
title: minCut
description: "Corte mínimo en tyrus:algorithm."
---

# minCut

`minCut(capacity, source, sink)` calcula un flujo máximo y devuelve su valor y las aristas de capacidad que cruzan el corte mínimo correspondiente.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `minCut(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize][]]` | O(V²E) |

```tyrus
import { minCut } from "tyrus:algorithm";

const result: [i32, [usize, usize][]] = minCut([[0, 2], [0, 0]], 0, 1);
console.log(result[0], result[1].length); // 2 1
```

## Resultado de estudio

<!-- @include: ../../../.fragments/modules/algorithm/min-cut/study-result.md -->
