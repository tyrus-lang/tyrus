---
title: floydWarshall
description: "Rutas más cortas entre todos los pares de tyrus:algorithm."
---

# floydWarshall

`floydWarshall(graph)` calcula las distancias más cortas entre todos los pares. La entrada puede ser una matriz de pesos `(i32?)[][]` o `Graph<N, i32>`; las ausencias representan aristas inexistentes.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `floydWarshall(matrix: (i32?)[][])` | `(i32?)[][]` | tiempo O(V³), memoria O(V²) |

```tyrus
import { floydWarshall } from "tyrus:algorithm";

const matrix: (i32?)[][] = [[0, 4, 2], [0, 0, 0], [0, 0, 0]];
const distances = floydWarshall(matrix);
console.log(distances[0][2] ?? -1); // 2
```
