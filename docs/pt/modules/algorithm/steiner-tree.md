---
title: steinerTree
description: "Árvore de conexão de terminais ponderada em tyrus:algorithm."
---

# steinerTree

`steinerTree(edges, vertexCount, terminals)` conecta os terminais solicitados por caminhos não direcionados ponderados e retorna as arestas selecionadas. Uma lista de terminais vazia retorna um array vazio; terminais inalcançáveis também retornam um array vazio.

| Assinatura | Retorno | Complexidade |
|------------|---------|--------------|
| `steinerTree(edges: [usize, usize, i32][], vertexCount: usize, terminals: usize[])` | `[usize, usize, i32][]` | O(T · (E + V) log V + E log V) |

```tyrus
import { steinerTree } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = steinerTree([[0, 1, 2], [1, 2, 1]], 3, [0, 2]);
console.log(tree.length); // 2
```
