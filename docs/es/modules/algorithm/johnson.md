---
title: johnson
description: "Rutas más cortas entre todos los pares en grafos dispersos de tyrus:algorithm."
---

# johnson

`johnson(graph)` calcula rutas más cortas entre todos los pares en grafos ponderados dispersos combinando reponderación con Dijkstra. Un ciclo negativo lanza `AlgorithmError`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `johnson(adj: [usize, i32][][])` | `(i32?)[][]` | O(VE + V(V + E) log V) |

```tyrus
import { johnson } from "tyrus:algorithm";

const distances = johnson([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []]);
console.log(distances[0][3] ?? -1); // 3
```
