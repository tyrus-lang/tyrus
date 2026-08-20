---
title: tarjanScc
description: "Componentes fuertemente conexos de Tarjan en tyrus:algorithm."
---

# tarjanScc

`tarjanScc(graph)` divide un grafo dirigido en componentes fuertemente conexos mediante el recorrido de bajo enlace de Tarjan. Acepta una lista de adyacencia o `Graph<N, W>`.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `tarjanScc(graph: usize[][])` | `usize[][]` | O(V + E) |
| `tarjanScc(graph: Graph<N, W>)` | `usize[][]` | O(V + E) |

Cada array interno contiene vértices que se alcanzan mutuamente. El orden depende del recorrido.

## Ejemplo

```tyrus
import { tarjanScc } from "tyrus:algorithm";

const components: usize[][] = tarjanScc([[1], [0]]);
console.log(components.length);  // 1
```

## Resultado de estudio

<!-- @include: ../../../.fragments/modules/algorithm/tarjan-scc/study-result.md -->
