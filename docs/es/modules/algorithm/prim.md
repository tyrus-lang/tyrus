---
title: prim
description: "Árbol de expansión mínima de Prim en tyrus:algorithm."
---

# prim

`prim(adjacency, origin)` construye un árbol de expansión mínima desde `origin` usando una cola de prioridad. En entradas desconectadas, devuelve el componente alcanzable desde `origin`.

| Firma | Retorno | Complejidad |
|-------|---------|-------------|
| `prim(adjacency: [usize, i32][][], origin: usize)` | `[usize, usize, i32][]` | O((V + E) log V) |

```tyrus
import { prim } from "tyrus:algorithm";

const tree: [usize, usize, i32][] = prim([[[1, 2]], [[0, 2], [2, 1]], [[0, 2], [1, 1]]], 0);
console.log(tree.length); // 2
```
