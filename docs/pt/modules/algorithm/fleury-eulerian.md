---
title: fleuryEulerian
description: "Travessia Euleriana de Fleury em tyrus:algorithm."
---

# fleuryEulerian

`fleuryEulerian(graph)` retorna um caminho que usa cada aresta exatamente uma vez, escolhendo arestas que não são pontes enquanto houver alternativas. Aceita uma lista não direcionada ou `Graph<N, W>` e retorna ausência quando o caminho não existe.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `fleuryEulerian(graph: usize[][])` | `usize[]?` | O(E(V + E)) |
| `fleuryEulerian(graph: Graph<N, W>)` | `usize[]?` | O(E(V + E)) |

A lista deve representar um grafo não direcionado com entradas simétricas. Um caminho bem-sucedido tem `E + 1` vértices.

## Exemplo

```tyrus
import { fleuryEulerian } from "tyrus:algorithm";

const path: usize[]? = fleuryEulerian([[1, 2], [0, 2], [0, 1]]);
if (path) {
    console.log(path.length);
    console.log("assert:", 4);
}
```
