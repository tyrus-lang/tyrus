---
title: countingSort
description: "Counting sort from tyrus:algorithm."
---

# countingSort

`countingSort(values, maxValue)` returns an ascending copy of non-negative integers in the inclusive range `0..maxValue`. Values outside that range are returned unchanged.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `countingSort(values: i32[], maxValue: i32)` | `i32[]` | O(n + maxValue) time and memory |

<!-- @include: ../../.fragments/modules/algorithm/counting-sort/countingsort.md -->
