---
title: spfa
description: "Menores caminhos baseados em fila de tyrus:algorithm."
---

# spfa

`spfa(graph, start)` calcula menores caminhos a partir de uma origem com pesos negativos e retorna distâncias e predecessores. Um ciclo negativo lança `AlgorithmError`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `spfa(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | pior caso O(VE), memória O(V) |

```tyrus
import { spfa } from "tyrus:algorithm";

const result = spfa([[[1, 2]], [[2, -1]], []], 0);
console.log(result[0][2]); // 1
```
