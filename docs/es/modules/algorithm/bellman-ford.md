---
title: Bellman-Ford
description: "Rutas más cortas de Bellman-Ford de tyrus:algorithm."
---

# Bellman-Ford

`bellmanFord(graph, start)` devuelve distancias y predecesores y admite pesos negativos. Un ciclo negativo lanza `AlgorithmError` con el código `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | tiempo O(VE), memoria O(V) |

```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const graph: [usize, i32][][] = [[[1, 2]], [[2, -1]], []];
    const result = bellmanFord(graph, 0);
    console.log(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    console.log(error.code);
}
```

## Resultado de estudio

`bellmanFordInfo` devuelve las métricas de todas las pasadas y relajaciones e informa un ciclo negativo alcanzable como dato, incluida la primera arista que todavía permite relajación.

<!-- @include: ../../../.fragments/modules/algorithm/bellman-ford/study-result.md -->
