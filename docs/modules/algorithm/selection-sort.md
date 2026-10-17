---
title: selectionSort
description: "Selection sort from tyrus:algorithm."
---

# selectionSort

`selectionSort(values)` returns an ascending copy by repeatedly selecting the smallest remaining value.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `selectionSort(values: i32[])` | `i32[]` | O(n²) time, O(1) auxiliary space |

<!-- @include: ../../.fragments/modules/algorithm/selection-sort/selectionsort.md -->

## Study result

| Export | Type | Purpose |
|--------|------|---------|
| `selectionSortInfo(values: i32[])` | Function | Returns an independent `SortInfo` snapshot and operation metrics |
| `SortInfo` | Data interface | Holds the original and sorted arrays, comparison count, and swap count |

`SortInfo` exposes `originalValues`, `sortedValues`, `comparisonCount`, and `swapCount`. Non-comparison sorts report zero comparisons and zero swaps because they do not compare values or exchange array elements. The input array is unchanged.
