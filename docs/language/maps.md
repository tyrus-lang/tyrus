---
title: Map
description: Map collections and their native methods.
---

# Map




## Native methods and properties

| Member | Signature | Behavior |
| --- | --- | --- |
| `size` | `usize` | Number of key-value pairs. |
| `set` | `set(key: K, value: V): Map<K, V>` | Inserts or replaces a value for a key and returns the map. |
| `get` | `get(key: K): V?` | Returns the value, or absence when the key is missing. |
| `getOrInsert` | `getOrInsert(key: K, fallback: V): V` | Returns the stored value, inserting the fallback only when the key is missing. |
| `has` | `has(key: K): boolean` | Checks whether a key is present. |
| `delete` | `delete(key: K): boolean` | Removes a key and reports whether it was present. |
| `keys` | `keys(): K[]` | Returns the keys as an array. |
| `values` | `values(): V[]` | Returns the values as an array. |
| `entries` | `entries(): [K, V][]` | Returns key-value pairs as an array; it can also be traversed with `for...of`. |

## Map

<!-- @include: ../.fragments/language/collections/map.md -->

`getOrInsert(key, value)` returns the value for `key`, inserting `value` first when the key is absent. The fallback expression is lazy and runs only when the key is absent. The result is a copy of the stored value: changing it does not change the map, so write a new value back with `set`.

A map owns its values. `set`, an index assignment, `getOrInsert` and the initial entries store a copy of the value they receive, and `get`, `map[key]`, `values()`, `entries()` and `for...of` return copies. This applies to nested values too: `groups.get("all")?.push(item)` changes only the copy that `get` returned, so store the new array back with `set`.

A map can be created from any array of pairs, not only from a literal. A repeated key keeps its last value:

<!-- @include: ../.fragments/language/collections/from-array.md -->
