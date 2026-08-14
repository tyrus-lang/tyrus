---
title: binarySearch
description: "Search an ascending integer array with binary search."
---

# binarySearch

Searches an ascending `i32[]` and returns the zero-based index as `usize?`. The result is absent when the value does not occur. The array must already be sorted in ascending order.

```tyrus
import { binarySearch } from "tyrus:algorithm";

const index: usize? = binarySearch([1, 2, 4, 7, 9], 7);
console.log(index ?? 99); // 3
```

The search runs in O(log n) time and uses O(1) auxiliary space.
