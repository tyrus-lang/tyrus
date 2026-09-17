---
title: Bellman-Ford
description: "Menores caminhos de Bellman-Ford de tyrus:algorithm."
---

# Bellman-Ford

`bellmanFord(graph, start)` retorna distâncias e predecessores e aceita pesos negativos. Um ciclo negativo lança `AlgorithmError` com o código `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `bellmanFord(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | tempo O(VE), memória O(V) |

<!-- @include: ../../../.fragments/modules/algorithm/bellman-ford/bellman-ford.md -->

## Resultado de estudo

`bellmanFordInfo` retorna as métricas de todas as passagens e relaxações e relata um ciclo negativo alcançável como dado, incluindo a primeira aresta que ainda permite relaxação.

<!-- @include: ../../../.fragments/modules/algorithm/bellman-ford/study-result.md -->
