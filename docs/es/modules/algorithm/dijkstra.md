---
title: Dijkstra
description: "Búsqueda de ruta más corta de Dijkstra de tyrus:algorithm."
---

# Dijkstra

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

## Resultado de estudio

`dijkstraInfo` devuelve las distancias provisionales, predecesores, relajaciones aceptadas, extracciones de la cola de prioridad y métricas de vértices finalizados para las mismas formas de entrada.

<!-- @include: ../../../.fragments/modules/algorithm/dijkstra/study-result.md -->
