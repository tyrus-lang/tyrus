---
title: SortedMap
description: "Ordered key-value map from tyrus:algorithm."
---

# SortedMap

`SortedMap<K, V>` is an ordered key → value map backed by a balanced binary search tree. It keeps every entry sorted by key. The native handle is released automatically when the binding goes out of scope.

## Construction

| Syntax | Description |
|--------|-------------|
| `SortedMap<K, V>()` | Create a new empty ordered map |

`K` can be any integer type, any float type, `boolean`, or `string`. `V` can be any type.

## Methods

| Method | Signature | Returns | Description |
|--------|-----------|---------|-------------|
| `set` | `(K, V) => void` | `void` | Insert or replace the entry for `key` |
| `get` | `(K) => V?` | `V?` | Value for `key`, or no value when absent |
| `has` | `(K) => boolean` | `boolean` | Whether `key` is present |
| `delete` | `(K) => boolean` | `boolean` | Remove the entry for `key`; returns `true` when it was present |
| `min` | `() => K?` | `K?` | Smallest key, or no value when empty |
| `max` | `() => K?` | `K?` | Largest key, or no value when empty |
| `len` | `() => usize` | `usize` | Number of entries |
| `isEmpty` | `() => boolean` | `boolean` | Whether the map is empty |
| `clear` | `() => void` | `void` | Remove all entries |

## Complexity

| Operation | Time Complexity |
|-----------|-----------------|
| `set` | O(log n) |
| `get` / `has` | O(log n) |
| `delete` | O(log n) |
| `min` / `max` | O(log n) |
| `len` / `isEmpty` | O(1) |
| `clear` | O(n) |

The tree stays balanced, so every lookup, insertion and deletion is logarithmic regardless of insertion order.

## Examples

### Complete example

```tyrus
import { SortedMap } from "tyrus:algorithm";

const main = (): void => {
    const m = SortedMap<i32, string>();
    m.set(3, "c");
    m.set(1, "a");
    m.set(2, "b");
    m.set(2, "B");

    console.log(m.len());            // 3 (the entry for key 2 was replaced)
    console.log(m.has(2));           // true
    console.log(m.get(2) ?? "none"); // "B"
    console.log(m.min() ?? 0);       // 1
    console.log(m.max() ?? 0);       // 3

    m.delete(2);
    console.log(m.has(2));           // false
    console.log(m.isEmpty());        // false

    m.clear();
    console.log(m.isEmpty());        // true
    console.log(m.len());            // 0
};
```

### String keys

```tyrus
import { SortedMap } from "tyrus:algorithm";

const main = (): void => {
    const m = SortedMap<string, i32>();
    m.set("banana", 2);
    m.set("apple", 1);
    m.set("cherry", 3);

    console.log(m.min() ?? "none");      // "apple"
    console.log(m.max() ?? "none");      // "cherry"
    console.log(m.get("apple") ?? 0);    // 1
};
```
