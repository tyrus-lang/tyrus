---
title: BinaryHeap
description: "Binary max-heap priority queue from tyrus:algorithm."
---

# BinaryHeap

`BinaryHeap<T>` implements a binary **max-heap** priority queue backed by native Rust. Elements are stored in a contiguous array and ordered by value, with the largest element always at the top.

## Construction

| Syntax | Description |
|--------|-------------|
| `BinaryHeap<T>()` | Create a new empty heap with default capacity |

The type parameter `T` determines the element type. `T` can be any comparable integer, float, or string type (`i8`–`i128`, `u8`–`u128`, `f32`, `f64`, `string`).

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `push` | `(T) => void` | `void` | Insert an element |
| `pop` | `() => T?` | `T?` | Remove and return the largest element, or empty if empty |
| `peek` | `() => T?` | `T?` | Return the largest element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the heap has no elements |
| `clear` | `() => void` | `void` | Remove all elements |
| `dispose` | `() => void` | `void` | Free the native handle |

The native handle is not released automatically; call `dispose()` deterministically or ensure the variable goes out of scope.

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| `push` | O(log n) |
| `pop` | O(log n) |
| `peek` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

## Examples

### Construction

```tyrus
import { BinaryHeap } from "tyrus:algorithm";

const bh = BinaryHeap<i32>();
```

### push

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.len());  // 3

bh.dispose();
```

### pop

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.pop());  // 10
console.log(bh.pop());  // 7
console.log(bh.pop());  // 3
console.log(bh.pop());  // empty

bh.dispose();
```

### peek

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);

console.log(bh.peek());  // 10

bh.dispose();
```

### len

```tyrus
const bh = BinaryHeap<i32>();

console.log(bh.len());  // 0

bh.push(5);
bh.push(1);

console.log(bh.len());  // 2

bh.dispose();
```

### isEmpty

```tyrus
const bh = BinaryHeap<i32>();

console.log(bh.isEmpty());  // true

bh.push(1);

console.log(bh.isEmpty());  // false

bh.dispose();
```

### clear

```tyrus
const bh = BinaryHeap<i32>();

bh.push(10);
bh.push(3);
bh.push(7);

console.log(bh.len());  // 3

bh.clear();

console.log(bh.isEmpty());  // true
console.log(bh.len());      // 0

bh.dispose();
```

### dispose

```tyrus
const bh = BinaryHeap<i32>();
bh.dispose();
```
