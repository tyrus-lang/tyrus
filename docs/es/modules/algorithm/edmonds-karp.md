---
title: edmondsKarp
description: "Flujo máximo de Edmonds-Karp en tyrus:algorithm."
---

# edmondsKarp

`edmondsKarp(capacity, source, sink)` calcula el flujo máximo en una matriz de capacidades y devuelve el valor y las aristas de flujo positivas.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `edmondsKarp(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(VE²) |

```tyrus
import { edmondsKarp } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = edmondsKarp([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```
