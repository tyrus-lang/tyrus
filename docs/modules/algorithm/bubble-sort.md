---
title: Bubble sort
description: "Direct and observable bubble sort execution from tyrus:algorithm."
---

# Bubble sort

The module offers two imported APIs. `bubbleSort(values)` returns an ascending copy immediately, while `BubbleSort(values)` creates an observable execution for studying every adjacent comparison and swap. Neither API changes the input array.

## Direct execution

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bubbleSort(values: i32[])` | `i32[]` | O(n²) worst case, O(n) best case |

```tyrus
import { bubbleSort } from "tyrus:algorithm";
const sorted: i32[] = bubbleSort([2, 4, 1, 3]);
console.log(sorted[0], sorted[3]);  // 1 4
```

## Observable execution

| Signature | Returns | Description |
|-----------|---------|-------------|
| `BubbleSort(values: i32[])` | `BubbleSort` | Creates an execution at the initial array state |
| `step()` | `boolean` | Performs exactly one adjacent comparison and reports whether a comparison ran |
| `run()` | `i32[]` | Completes the execution and returns a copy of the sorted state |
| `values()` | `i32[]` | Returns a copy of the current array state |
| `done()` | `boolean` | Reports whether sorting is complete |
| `left()` | `usize` | Index on the left side of the latest comparison |
| `right()` | `usize` | Index on the right side of the latest comparison |
| `swapped()` | `boolean` | Reports whether the latest comparison exchanged its values |
| `pass()` | `usize` | Zero-based pass of the latest comparison |
| `comparisons()` | `usize` | Number of comparisons performed since construction or reset |
| `swaps()` | `usize` | Number of exchanges performed since construction or reset |
| `reset()` | `void` | Restores the original input and clears progress and counters |

`BubbleSort` must be imported explicitly from `tyrus:algorithm`. The execution is released automatically when its binding leaves scope.

<!-- @include: ../../.fragments/modules/algorithm/bubble-sort/observable.md -->
