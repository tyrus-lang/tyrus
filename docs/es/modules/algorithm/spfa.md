---
title: spfa
description: "Rutas más cortas basadas en cola de tyrus:algorithm."
---

# spfa

`spfa(graph, start)` calcula rutas más cortas desde un origen con pesos negativos y devuelve distancias y predecesores. Un ciclo negativo lanza `AlgorithmError`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `spfa(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | peor caso O(VE), memoria O(V) |

```tyrus
import { spfa } from "tyrus:algorithm";

const result = spfa([[[1, 2]], [[2, -1]], []], 0);
console.log(result[0][2]); // 1
```
