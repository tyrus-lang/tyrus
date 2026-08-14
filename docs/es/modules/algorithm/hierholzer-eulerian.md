---
title: hierholzerEulerian
description: "Recorrido Euleriano de Hierholzer en tyrus:algorithm."
---

# hierholzerEulerian

`hierholzerEulerian(graph)` construye un camino que usa cada arista exactamente una vez uniendo ciclos cerrados. Acepta una lista no dirigida o `Graph<N, W>` y devuelve ausencia si no existe.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `hierholzerEulerian(graph: usize[][])` | `usize[]?` | O(V + E) |
| `hierholzerEulerian(graph: Graph<N, W>)` | `usize[]?` | O(V + E) |

La lista debe representar un grafo no dirigido con entradas simétricas. Un camino válido tiene `E + 1` vértices.

## Ejemplo

```tyrus
import { hierholzerEulerian } from "tyrus:algorithm";

const path: usize[]? = hierholzerEulerian([[1, 2], [0, 2], [0, 1]]);
if (path) {
    console.log(path.length);
    console.log("assert:", 4);
}
```
