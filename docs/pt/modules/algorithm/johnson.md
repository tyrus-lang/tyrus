---
title: johnson
description: "Menores caminhos entre todos os pares em grafos esparsos de tyrus:algorithm."
---

# johnson

`johnson(graph)` calcula menores caminhos entre todos os pares em grafos ponderados esparsos combinando reponderação com Dijkstra. Um ciclo negativo lança `AlgorithmError`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `johnson(adj: [usize, i32][][])` | `(i32?)[][]` | O(VE + V(V + E) log V) |

```tyrus
import { johnson } from "tyrus:algorithm";

const distances = johnson([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []]);
console.log(distances[0][3] ?? -1); // 3
```
