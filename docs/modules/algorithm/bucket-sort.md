---
title: bucketSort
description: "Bucket sort from tyrus:algorithm."
---

# bucketSort

`bucketSort(values)` distributes an `i32[]` across range-proportional buckets and sorts each bucket before concatenation.

| Signature | Returns | Complexity |
|-----------|---------|------------|
| `bucketSort(values: i32[])` | `i32[]` | O(n + k) expected, O(n²) worst case |

<!-- @include: ../../.fragments/modules/algorithm/bucket-sort/bucketsort.md -->
