---
title: SPFA
description: "Queue-based shortest paths from tyrus:algorithm."
---

# SPFA

`spfa(graph, start)` computes single-source shortest paths with negative weights and returns distances plus predecessors. A negative cycle throws `AlgorithmError` with code `ERR_ALGORITHM_NEGATIVE_CYCLE`.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `spfa(adj: [usize, i32][][], start: usize)` | `[i32[], usize?[]]` | O(VE) worst case, O(V) memory |

<!-- @include: ../../.fragments/modules/algorithm/spfa/spfa.md -->

## Study result

`spfaInfo` adds queue pushes, queue pops, maximum queue size, and the shared shortest-path metrics. It preserves `AlgorithmError` for a reachable negative cycle.

<!-- @include: ../../.fragments/modules/algorithm/spfa/study-result.md -->
