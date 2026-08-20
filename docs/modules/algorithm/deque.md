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

`popFront`, `popBack`, `peekFront`, and `peekBack` return `T?` — call with a presence check or default value.

The native handle is released automatically when the binding goes out of scope.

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

```

### popFront

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

const p1: i32? = dq.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = dq.popFront();
if (p2) {
    console.log(p2);  // 2
}

const p3: i32? = dq.popFront();
if (p3) {
    console.log(p3);  // 3
}

const p4: i32? = dq.popFront();
console.log(p4 ?? -1);  // -1

```

### popBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushBack(3);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 3
}

const p2: i32? = dq.popBack();
if (p2) {
    console.log(p2);  // 2
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

const p4: i32? = dq.popBack();
console.log(p4 ?? -1);  // -1

```

### peekFront and peekBack

```tyrus
const dq = Deque<i32>();

dq.pushBack(10);
dq.pushBack(20);

const f: i32? = dq.peekFront();
if (f) {
    console.log(f);  // 10
}

const b: i32? = dq.peekBack();
if (b) {
    console.log(b);  // 20
}

console.log(dq.len());  // 2

```

### len

```tyrus
const dq = Deque<i32>();

console.log(dq.len());  // 0

dq.pushBack(1);
dq.pushFront(2);

console.log(dq.len());  // 2

```

### isEmpty

```tyrus
const dq = Deque<i32>();

console.log(dq.isEmpty());  // true

dq.pushBack(1);

console.log(dq.isEmpty());  // false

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

```

### Mixed pushFront and popBack (queue behavior)

```tyrus
const dq = Deque<i32>();

dq.pushBack(1);
dq.pushBack(2);
dq.pushFront(0);

const p1: i32? = dq.popBack();
if (p1) {
    console.log(p1);  // 2
}

const p2: i32? = dq.popFront();
if (p2) {
    console.log(p2);  // 0
}

const p3: i32? = dq.popBack();
if (p3) {
    console.log(p3);  // 1
}

console.log(dq.isEmpty());  // true

```

