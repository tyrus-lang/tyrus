---
title: findCutVertices
description: "Detecção de vértices de articulação em tyrus:algorithm."
---

# findCutVertices

`findCutVertices(graph)` retorna vértices cuja remoção desconecta um grafo não direcionado. Aceita uma lista de adjacência ou `Graph<N, W>`.

| Assinatura | Retorno | Complexidade |
|-----------|---------|------------|
| `findCutVertices(graph: usize[][])` | `usize[]` | O(V + E) |
| `findCutVertices(graph: Graph<N, W>)` | `usize[]` | O(V + E) |

A lista deve conter entradas simétricas. Cada vértice aparece uma única vez.

## Exemplo

```tyrus
import { findCutVertices } from "tyrus:algorithm";

const cuts: usize[] = findCutVertices([[1, 2], [0, 2, 3], [0, 1], [1]]);
console.log(cuts.length);
console.log("assert:", 1);
```
