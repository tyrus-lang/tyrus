---
title: Bubble sort
description: "Direct Bubble Sort and an immutable study result with deterministic metrics."
---

# Bubble sort

The module offers two imported functions. `bubbleSort(values)` returns an ascending copy for direct use, while `bubbleSortInfo(values)` returns immutable input/output snapshots and semantic counters for studying the algorithm. Neither function changes the input array.

## Direct execution

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) worst and average case, O(n) best case |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]); // 1 4
```

## Study result

| Export | Kind | Purpose |
|--------|------|---------|
| `bubbleSortInfo(values: i32[])` | Function | Returns a `BubbleSortInfo` without changing `values` |
| `SortInfo` | Data interface | Common readonly fields for sorting study results |
| `BubbleSortInfo` | Data interface extending `SortInfo` | Adds the Bubble Sort pass count |
| `SortInfoMethods` | Behavior interface | Adds `original()`, `sorted()`, `comparisons()`, and `swaps()` |
| `BubbleSortInfoMethods` | Behavior interface | Adds `passes()` |

The data interfaces expose readonly fields: `originalValues`, `sortedValues`, `comparisonCount`, `swapCount`, and, on `BubbleSortInfo`, `passCount`. Arrays are readonly snapshots allocated independently from the input. Import the result interface and each `at` behavior interface whose methods the file calls.

<!-- @include: ../../.fragments/modules/algorithm/bubble-sort/study-result.md -->

## Metric definitions

- `comparisonCount` increments once for every adjacent pair evaluated by the inner loop.
- `swapCount` increments once when an adjacent comparison exchanges two values.
- `passCount` increments after each completed traversal of the current unsorted prefix, including the final traversal that performs no swap and stops early.
- Empty and single-element inputs perform zero comparisons, swaps, and passes.

Bubble Sort is stable because equal values are never exchanged. The instrumented variant has the same O(n²) worst-case and O(n) best-case running time as the direct function, plus O(n) result storage for the original and sorted snapshots. Static characteristics such as stability and complexity remain in this documentation instead of being repeated in every result value. The current API intentionally accepts only `i32[]`.

