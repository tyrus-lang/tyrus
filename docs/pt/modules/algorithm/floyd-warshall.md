---
title: floydWarshall
description: "Menores caminhos entre todos os pares de tyrus:algorithm."
---

# floydWarshall

`floydWarshall(graph)` calcula as menores distâncias entre todos os pares. A entrada pode ser uma matriz de pesos `(i32?)[][]` ou `Graph<N, i32>`; ausências representam arestas inexistentes.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `floydWarshall(matrix: (i32?)[][])` | `(i32?)[][]` | tempo O(V³), memória O(V²) |

```tyrus
import { floydWarshall } from "tyrus:algorithm";

const matrix: (i32?)[][] = [[0, 4, 2], [0, 0, 0], [0, 0, 0]];
const distances = floydWarshall(matrix);
console.log(distances[0][2] ?? -1); // 2
```
