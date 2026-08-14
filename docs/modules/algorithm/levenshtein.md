---
title: levenshtein
description: "Calculate the byte-based edit distance between two strings."
---

# levenshtein

Returns the minimum number of insertions, deletions, and substitutions needed to transform one string into another. Distance is measured over UTF-8 bytes.

```tyrus
import { levenshtein } from "tyrus:algorithm";

const distance: usize = levenshtein("kitten", "sitting");
console.log(distance); // 3
```

The algorithm runs in O(nm) time and O(m) auxiliary space.
