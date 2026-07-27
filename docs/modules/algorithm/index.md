---
title: Algorithm
description: "Native algorithm primitives: disjoint sets and priority queues."
---

# Algorithm

Import algorithm data structures from `tyrus:algorithm`. The module provides native, high-performance implementations of classic data structures. All types are generic and must be explicitly freed with `dispose()` or via automatic scope cleanup.

| Algorithm | Description | Page |
|-----------|-------------|------|
| `UnionFind<T>` | Disjoint set (union-find) with path compression and union by rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Binary max-heap priority queue | [BinaryHeap](./binary-heap) |
