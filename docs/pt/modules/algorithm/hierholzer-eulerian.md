---
title: hierholzerEulerian
description: "Travessia Euleriana de Hierholzer em tyrus:algorithm."
---

# hierholzerEulerian

`hierholzerEulerian(graph)` constrói um caminho que usa cada aresta exatamente uma vez, unindo ciclos fechados. Aceita uma lista não direcionada ou `Graph<N, W>` e retorna ausência quando o caminho não existe.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `hierholzerEulerian(graph: usize[][])` | `usize[]?` | O(V + E) |
| `hierholzerEulerian(graph: Graph<N, W>)` | `usize[]?` | O(V + E) |

A lista deve representar um grafo não direcionado com entradas simétricas. Um caminho bem-sucedido tem `E + 1` vértices.

## Exemplo

```tyrus
import { hierholzerEulerian } from "tyrus:algorithm";

const path: usize[]? = hierholzerEulerian([[1, 2], [0, 2], [0, 1]]);
if (path) {
    console.log(path.length);
    console.log("assert:", 4);
}
```
