---
title: Deque
description: "Double-ended queue data structure from tyrus:algorithm."
---

# Deque

`Deque<T>` implements a double-ended queue with amortized O(1) insertion and removal at both ends.

## Construction

| Syntax | Description |
|--------|-------------|
| `Deque<T>()` | Create a new empty deque |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Add an element to the front |
| `pushBack` | `(T) => void` | `void` | Add an element to the back |
| `popFront` | `() => T?` | `T?` | Remove and return the front element, or empty if empty |
| `popBack` | `() => T?` | `T?` | Remove and return the back element, or empty if empty |
| `peekFront` | `() => T?` | `T?` | Return the front element without removing it, or empty if empty |
| `peekBack` | `() => T?` | `T?` | Return the back element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the deque has no elements |
| `clear` | `() => void` | `void` | Remove all elements |
| `dispose` | `() => void` | `void` | Free the native handle |

`popFront`, `popBack`, `peekFront`, and `peekBack` return `T?` — call with a presence check or default value.

The native handle is not released automatically; call `dispose()` deterministically or ensure the variable goes out of scope.

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | Amortized O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `peekFront` | O(1) |
| `peekBack` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(1) |

## Examples

### Construction

```tyrus
import { Deque } from "tyrus:algorithm";

const dq = Deque<i32>();
```

### pushFront and pushBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(2);
dq.pushBack(3);
dq.pushFront(1);

console.log(dq.len());  // 3

dq.dispose();
```

### popFront

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.popFront());  // 1
console.log(dq.popFront());  // 2
console.log(dq.popFront());  // 3
console.log(dq.popFront());  // empty

dq.dispose();
```

### popBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.popBack());  // 3
console.log(dq.popBack());  // 2
console.log(dq.popBack());  // 1
console.log(dq.popBack());  // empty

dq.dispose();
```

### peekFront and peekBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(10);
dq.pushBack(20);

console.log(dq.peekFront());  // 10
console.log(dq.peekBack());   // 20

console.log(dq.len());  // 2

dq.dispose();
```

### len

```tyrus
const dq = Deque<i32>();

console.log(dq.len());  // 0

dq.pushBack(1);
dq.pushFront(2);

console.log(dq.len());  // 2

dq.dispose();
```

### isEmpty

```tyrus
const dq = Deque<i32>();

console.log(dq.isEmpty());  // true

dq.pushBack(1);

console.log(dq.isEmpty());  // false

dq.dispose();
```

### clear

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

console.log(dq.len());  // 3

dq.clear();

console.log(dq.isEmpty());  // true
console.log(dq.len());      // 0

dq.dispose();
```

### Mixed pushFront and popBack (queue behavior)

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);

console.log(dq.popBack());   // 2
console.log(dq.popFront());  // 0
console.log(dq.popBack());   // 1
console.log(dq.isEmpty());   // true

dq.dispose();
```

### dispose

```tyrus
const dq = Deque<i32>();
dq.dispose();
```
