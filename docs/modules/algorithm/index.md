---
title: Algorithm
description: "Native algorithm primitives: disjoint sets, priority queues, frequency counters, double-ended queues, Fenwick trees, segment trees, sparse tables, bit sets, and linked lists."
---

# Algorithm

Import algorithm data structures from `tyrus:algorithm`. The module provides native, high-performance implementations of classic data structures. All types are generic except `FenwickTree`, `SegmentTree`, `SparseTable`, `SegmentTreeLazy`, and `BitSet`. Native handles are released automatically when their binding goes out of scope.

| Algorithm | Description | Page |
|-----------|-------------|------|
| `UnionFind<T>` | Disjoint set (union-find) with path compression and union by rank | [UnionFind](./union-find) |
| `BinaryHeap<T>` | Binary max-heap priority queue | [BinaryHeap](./binary-heap) |
| `Counter<T>` | Frequency counter with insertion-order preservation | [Counter](./counter) |
| `Deque<T>` | Double-ended queue | [Deque](./deque) |
| `FenwickTree` | Fenwick tree (binary indexed tree) for prefix sums | [FenwickTree](./fenwick-tree) |
| `SegmentTree` | Segment tree for range queries and point updates | [SegmentTree](./segment-tree) |
| `SparseTable` | Immutable RMQ table for range minimum queries | [SparseTable](./sparse-table) |
| `SegmentTreeLazy` | Segment tree for range queries and range additions | [SegmentTreeLazy](./segment-tree-lazy) |
| `BitSet` | Compact bit set with set-theoretic operations | [BitSet](./bit-set) |
| `LinkedList<T>` | Singly linked list | [LinkedList](./linked-list) |
| `DoubleLinkedList<T>` | Doubly linked list | [DoubleLinkedList](./double-linked-list) |
