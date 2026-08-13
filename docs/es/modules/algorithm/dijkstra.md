---
title: dijkstra
description: "Búsqueda de ruta más corta de Dijkstra de tyrus:algorithm."
---

# dijkstra

`dijkstra(graph, start, end)` devuelve `[path, distance]` o ausencia cuando el destino es inalcanzable. Las aristas deben tener pesos `i32` no negativos; la entrada puede ser una lista de adyacencia ponderada o `Graph<N, i32>`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `dijkstra(adj: [usize, i32][][], start: usize, end: usize)` | `[usize[], i32]?` | O((V + E) log V) |
| `dijkstra(graph: Graph<N, i32>, start: usize, end: usize)` | `[usize[], i32]?` | O((V + E) log V) |

```tyrus
import { dijkstra } from "tyrus:algorithm";

const result: [usize[], i32]? = dijkstra([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []], 0, 3);
if (result) { console.log(result[0], result[1]); } // [0, 2, 3] 3
```
