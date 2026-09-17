---
title: SPFA
description: "Rutas más cortas basadas en cola de tyrus:algorithm."
---

# SPFA

`spfa(graph, start)` calcula rutas más cortas desde un origen con pesos negativos y devuelve distancias y predecesores. Un ciclo negativo lanza `AlgorithmError`.

| Firma | Devuelve | Complejidad |
|-------|----------|-------------|
| `spfa(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | peor caso O(VE), memoria O(V) |

<!-- @include: ../../../.fragments/modules/algorithm/spfa/spfa.md -->

## Resultado de estudio

`spfaInfo` agrega inserciones y extracciones de la cola, tamaño máximo de la cola y las métricas compartidas de camino mínimo. Conserva `AlgorithmError` para un ciclo negativo alcanzable.

<!-- @include: ../../../.fragments/modules/algorithm/spfa/study-result.md -->
