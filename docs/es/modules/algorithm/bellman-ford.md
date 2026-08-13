---
title: bellmanFord
description: "Rutas más cortas de Bellman-Ford de tyrus:algorithm."
---

# bellmanFord

`bellmanFord(graph, start)` devuelve distancias y predecesores y admite pesos negativos. Un ciclo negativo lanza `AlgorithmError` con el código `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | tiempo O(VE), memoria O(V) |

```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const result = bellmanFord([[[1, 2]], [[2, -1]], []], 0);
    console.log(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    console.log(error.code);
}
```
