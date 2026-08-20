---
title: zAlgorithm
description: "Build the prefix-match array for a string."
---

# zAlgorithm

Returns a `usize[]` where each position stores the length of the longest prefix of the input that starts at that position. The first value is always zero.

```tyrus
import { zAlgorithm } from "tyrus:algorithm";

const values: usize[] = zAlgorithm("aabcaab");
console.log(values[1], values[4]); // 1 3
```

## Study result

<!-- @include: ../../.fragments/modules/algorithm/z-algorithm/study-result.md -->

The algorithm runs in O(n) time and uses O(n) space for the result.
