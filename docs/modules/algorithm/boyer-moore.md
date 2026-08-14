---
title: boyerMoore
description: "Find substring matches with the bad-character rule."
---

# boyerMoore

Returns every zero-based byte offset where `pattern` occurs in `text`, skipping comparisons with a bad-character shift.

```tyrus
import { boyerMoore } from "tyrus:algorithm";

const matches: usize[] = boyerMoore("ababa", "aba");
console.log(matches[0], matches[1]); // 0 2
```

The search uses O(nm) worst-case time and O(1) auxiliary space for its byte lookup table.
