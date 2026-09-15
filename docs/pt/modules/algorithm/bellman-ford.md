---
title: Bellman-Ford
description: "Menores caminhos de Bellman-Ford de tyrus:algorithm."
---

# Bellman-Ford

`bellmanFord(graph, start)` retorna distâncias e predecessores e aceita pesos negativos. Um ciclo negativo lança `AlgorithmError` com o código `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | tempo O(VE), memória O(V) |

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

## Resultado de estudo

`bellmanFordInfo` retorna as métricas de todas as passagens e relaxações e relata um ciclo negativo alcançável como dado, incluindo a primeira aresta que ainda permite relaxação.

<!-- @include: ../../../.fragments/modules/algorithm/bellman-ford/study-result.md -->
