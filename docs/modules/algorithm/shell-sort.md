---
title: shellSort
description: "Shell sort from tyrus:algorithm."
---

# shellSort

`shellSort(values)` returns an ascending copy using gap-based insertion passes. It reduces long-distance inversions before the final insertion pass.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `shellSort(values: i32[])` | `i32[]` | O(n²) worst case, O(n log n) typical |

<!-- @include: ../../.fragments/modules/algorithm/shell-sort/shellsort.md -->
