---
title: topologicalSortKahn
description: "Ordenação topológica de Kahn em tyrus:algorithm."
---

# topologicalSortKahn

`topologicalSortKahn(graph)` retorna uma ordenação topológica de um grafo acíclico direcionado. Aceita uma lista de adjacência ou `Graph<N, W>` e retorna ausência quando um ciclo impede a ordenação completa.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `topologicalSortKahn(graph: usize[][])` | `usize[]?` | O(V + E) |
| `topologicalSortKahn(graph: Graph<N, W>)` | `usize[]?` | O(V + E) |

O resultado contém cada vértice uma vez. Um resultado opcional vazio indica um ciclo direcionado.

## Exemplo

```tyrus
import { topologicalSortKahn } from "tyrus:algorithm";

const order: usize[]? = topologicalSortKahn([[1], []]);
if (order) {
    console.log(order[0]);  // 0
}
```

## Resultado de estudo

<!-- @include: ../../../.fragments/modules/algorithm/topological-sort-kahn/study-result.md -->
