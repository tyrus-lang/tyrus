---
title: SPFA
description: "Menores caminhos baseados em fila de tyrus:algorithm."
---

# SPFA

`spfa(graph, start)` calcula menores caminhos a partir de uma origem com pesos negativos e retorna distâncias e predecessores. Um ciclo negativo lança `AlgorithmError`.

| Assinatura | Retorna | Complexidade |
|------------|---------|--------------|
| `spfa(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | pior caso O(VE), memória O(V) |

```tyrus
import { spfa } from "tyrus:algorithm";

const result = spfa([[[1, 2]], [[2, -1]], []], 0);
console.log(result[0][2]); // 1
```

## Resultado de estudo

`spfaInfo` adiciona inserções e remoções da fila, tamanho máximo da fila e as métricas compartilhadas de menor caminho. Ele preserva `AlgorithmError` para um ciclo negativo alcançável.

<!-- @include: ../../../.fragments/modules/algorithm/spfa/study-result.md -->
