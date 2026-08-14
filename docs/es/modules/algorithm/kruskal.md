---
title: kruskal
description: "Árbol de expansión mínima de Kruskal en tyrus:algorithm."
---

# kruskal

`kruskal(edges, vertexCount)` ordena las aristas ponderadas y selecciona cada arista que une dos componentes distintos. Devuelve un bosque de expansión mínima cuando la entrada está desconectada.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `kruskal(edges: [usize, usize, i32][], vertexCount: usize)` | `[usize, usize, i32][]` | O(E log E) |

```tyrus
import { kruskal } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = kruskal([[0, 1, 4], [0, 2, 2], [1, 2, 1]], 3);
console.log(tree.length); // 2
```
