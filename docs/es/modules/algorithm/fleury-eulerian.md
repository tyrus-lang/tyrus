---
title: fleuryEulerian
description: "Recorrido Euleriano de Fleury en tyrus:algorithm."
---

# fleuryEulerian

`fleuryEulerian(graph)` devuelve un camino que usa cada arista exactamente una vez, eligiendo aristas que no son puentes mientras haya alternativas. Acepta una lista no dirigida o `Graph<N, W>` y devuelve ausencia si no existe.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `fleuryEulerian(graph: usize[][])` | `usize[]?` | O(E(V + E)) |
| `fleuryEulerian(graph: Graph<N, W>)` | `usize[]?` | O(E(V + E)) |

La lista debe representar un grafo no dirigido con entradas simétricas. Un camino válido tiene `E + 1` vértices.

## Ejemplo

```tyrus
import { fleuryEulerian } from "tyrus:algorithm";

const path: usize[]? = fleuryEulerian([[1, 2], [0, 2], [0, 1]]);
if (path) {
    console.log(path.length);
    console.log("assert:", 4);
}
```
