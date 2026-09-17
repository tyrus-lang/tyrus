---
title: timSort
description: "Hybrid comparison sort from tyrus:algorithm."
---

# timSort

`timSort(values)` returns an ascending copy using the standard library's optimized hybrid comparison sort, combining run detection and insertion/merge techniques.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `timSort(values: i32[])` | `i32[]` | O(n log n) worst case |

<!-- @include: ../../.fragments/modules/algorithm/tim-sort/timsort.md -->
