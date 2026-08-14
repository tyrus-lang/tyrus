---
title: edmondsKarp
description: "Fluxo máximo de Edmonds-Karp em tyrus:algorithm."
---

# edmondsKarp

`edmondsKarp(capacity, source, sink)` calcula o fluxo máximo em uma matriz de capacidades e retorna o valor e as arestas de fluxo positivas.

| Assinatura | Retorno | Complexidade |
|------------|---------|--------------|
| `edmondsKarp(capacity: i32[][], source: usize, sink: usize)` | `[i32, [usize, usize, i32][]]` | O(VE²) |

```tyrus
import { edmondsKarp } from "tyrus:algorithm";

const result: [i32, [usize, usize, i32][]] = edmondsKarp([[0, 2], [0, 0]], 0, 1);
console.log(result[0]); // 2
```
