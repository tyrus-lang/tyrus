---
title: steinerTree
description: "Árbol de conexión ponderado de terminales en tyrus:algorithm."
---

# steinerTree

`steinerTree(edges, vertexCount, terminals)` conecta los terminales solicitados mediante caminos no dirigidos ponderados y devuelve las aristas seleccionadas. Una lista de terminales vacía devuelve un array vacío; los terminales inalcanzables también devuelven un array vacío.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `steinerTree(edges: [usize, usize, i32][], vertexCount: usize, terminals: usize[])` | `[usize, usize, i32][]` | O(T · (E + V) log V + E log V) |

```tyrus
import { steinerTree } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = steinerTree([[0, 1, 2], [1, 2, 1]], 3, [0, 2]);
console.log(tree.length); // 2
```
