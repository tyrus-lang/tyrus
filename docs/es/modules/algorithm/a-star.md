---
title: aStar
description: "Búsqueda heurística de ruta más corta de tyrus:algorithm."
---

# aStar

`aStar(graph, start, end, heuristic)` busca una ruta más corta usando un valor heurístico `i32` por vértice. Una heurística admisible conserva la optimalidad.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `aStar(adj: [usize, i32][][], start: usize, end: usize, heuristic: i32[])` | `[usize[], i32]?` | O((V + E) log V) |

```tyrus
import { aStar } from "tyrus:algorithm";

const result: [usize[], i32]? = aStar([[[1, 4], [2, 2]], [[3, 5]], [[3, 1]], []], 0, 3, [3, 1, 1, 0]);
if (result) { console.log(result[1]); } // 3
```
