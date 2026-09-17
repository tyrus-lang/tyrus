---
title: Johnson
description: "Menores caminhos entre todos os pares em grafos esparsos de tyrus:algorithm."
---

# Johnson

`johnson(graph)` calcula menores caminhos entre todos os pares em grafos ponderados esparsos combinando reponderação com Dijkstra. Um ciclo negativo lança `AlgorithmError`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `johnson(adj: [usize, i32][][])` | `(i32?)[][]` | O(VE + V(V + E) log V) |

<!-- @include: ../../../.fragments/modules/algorithm/johnson/johnson.md -->

## Resultado de estudo

`johnsonInfo` retorna a matriz de distâncias de todos os pares junto às contagens de reponderações, relaxações do Bellman-Ford inicial e execuções de Dijkstra.

<!-- @include: ../../../.fragments/modules/algorithm/johnson/study-result.md -->
