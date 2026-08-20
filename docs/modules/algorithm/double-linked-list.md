---
title: DoubleLinkedList
description: "Doubly linked list data structure from tyrus:algorithm."
---

# DoubleLinkedList

`DoubleLinkedList<T>` implements a doubly linked list with O(1) insertion and removal at both ends.

## Construction

| Syntax | Description |
|--------|-------------|
| `DoubleLinkedList<T>()` | Create a new empty doubly linked list |
| `DoubleLinkedList.fromArray(arr)` | Create a doubly linked list with the elements of `arr` in order |

The type parameter `T` determines the element type. `T` can be a scalar value type (`boolean`, `char`, integer, or float); heap-owned values such as `string` are not supported.

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `pushFront` | `(T) => void` | `void` | Add an element to the front |
| `pushBack` | `(T) => void` | `void` | Add an element to the back |
| `popFront` | `() => T?` | `T?` | Remove and return the front element, or empty if empty |
| `popBack` | `() => T?` | `T?` | Remove and return the back element, or empty if empty |
| `front` | `() => T?` | `T?` | Return the front element without removing it, or empty if empty |
| `back` | `() => T?` | `T?` | Return the back element without removing it, or empty if empty |
| `len` | `() => usize` | `usize` | Number of elements |
| `isEmpty` | `() => boolean` | `boolean` | Whether the list has no elements |
| `clear` | `() => void` | `void` | Remove all elements |

`popFront`, `popBack`, `front`, and `back` return `T?` — call with a presence check or default value.

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| `pushFront` | O(1) |
| `pushBack` | O(1) |
| `popFront` | O(1) |
| `popBack` | O(1) |
| `front` | O(1) |
| `back` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |
| `clear` | O(n) |

## Examples

### Construction

```tyrus
import { DoubleLinkedList } from "tyrus:algorithm";

const dll = DoubleLinkedList<i32>();
```

### pushFront and pushBack

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushFront(1);
dll.pushBack(2);
dll.pushBack(3);

console.log(dll.len());  // 3

```

### front and back

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(10);
dll.pushBack(20);

const f: i32? = dll.front();
if (f) {
    console.log(f);  // 10
}

const b: i32? = dll.back();
if (b) {
    console.log(b);  // 20
}

```

### popFront

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p1: i32? = dll.popFront();
if (p1) {
    console.log(p1);  // 1
}

const p2: i32? = dll.popFront();
if (p2) {
    console.log(p2);  // 2
}

console.log(dll.len());  // 1

```

### popBack

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

const p: i32? = dll.popBack();
if (p) {
    console.log(p);  // 3
}

console.log(dll.len());  // 2

```

### len

```tyrus
const dll = DoubleLinkedList<i32>();

console.log(dll.len());  // 0

dll.pushBack(1);
dll.pushFront(2);

console.log(dll.len());  // 2

```

### isEmpty

```tyrus
const dll = DoubleLinkedList<i32>();

console.log(dll.isEmpty());  // true

dll.pushBack(1);

console.log(dll.isEmpty());  // false

```

### clear

```tyrus
const dll = DoubleLinkedList<i32>();

dll.pushBack(1);
dll.pushBack(2);
dll.pushBack(3);

console.log(dll.len());  // 3

dll.clear();

console.log(dll.isEmpty());  // true
console.log(dll.len());      // 0

```

### fromArray

```tyrus
const vals: i32[] = [7, 8, 9];
const dll = DoubleLinkedList.fromArray(vals);

console.log(dll.len());  // 3

const f: i32? = dll.front();
if (f) {
    console.log(f);  // 7
}

const b: i32? = dll.back();
if (b) {
    console.log(b);  // 9
}
```
