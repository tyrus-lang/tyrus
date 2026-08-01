---
title: Algorithm
description: "Native algorithm primitives: disjoint sets, priority queues, frequency counters, double-ended queues, and Fenwick trees."
---

# Algorithm

Import algorithm data structures from `tyrus:algorithm`. The module provides native, high-performance implementations of classic data structures. All types are generic and must be explicitly freed with `dispose()` or via automatic scope cleanup.

| Algorithm | Description | Page |
|-----------|-------------|------|
| `UnionFind<T>` | Disjoint set (union-find) with path compression and union by rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Binary max-heap priority queue | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Frequency counter with insertion-order preservation | [Counter](./counter) |
| `Deque<T>` | Double-ended queue | [Deque](./deque) |
| `FenwickTree` | Fenwick tree (binary indexed tree) for prefix sums | [FenwickTree](./fenwick-tree) |
