---
title: bellmanFord
description: "Menores caminhos de Bellman-Ford de tyrus:algorithm."
---

# bellmanFord

`bellmanFord(graph, start)` retorna distâncias e predecessores e aceita pesos negativos. Um ciclo negativo lança `AlgorithmError` com o código `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | tempo O(VE), memória O(V) |

```tyrus
import { AlgorithmError, bellmanFord } from "tyrus:algorithm";

try {
    const result = bellmanFord([[[1, 2]], [[2, -1]], []], 0);
    console.log(result[0]); // [0, 2, 1]
} catch (error: AlgorithmError) {
    console.log(error.code);
}
```
