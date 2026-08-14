---
title: biconnectedComponents
description: "Descomposición en componentes biconexos en tyrus:algorithm."
---

# biconnectedComponents

`biconnectedComponents(graph)` descompone un grafo no dirigido en componentes biconexos de aristas mediante un recorrido de bajo enlace. Acepta una lista de adyacencia o `Graph<N, W>`.

| Firma | Retorno | Complejidad |
|-----------|---------|------------|
| `biconnectedComponents(graph: usize[][])` | `[usize, usize][][]` | O(V + E) |
| `biconnectedComponents(graph: Graph<N, W>)` | `[usize, usize][][]` | O(V + E) |

Cada array interno contiene las aristas de un componente como pares de vértices. Los puentes forman componentes unitarios.

## Ejemplo

```tyrus
import { biconnectedComponents } from "tyrus:algorithm";

const components: [usize, usize][][] = biconnectedComponents([[1, 2], [0, 2, 3], [0, 1], [1]]);
console.log(components.length);
console.log("assert:", 2);
```
