---
title: Map
description: Map collections and the Record utility type.
---

# Map

`Record<K, V>` resolves to a fixed object type when `K` is a union of string literal keys, and to a dynamic `Map<K, V>` when `K` is open, such as `string`.

## Record

<!-- @include: ../.fragments/language/collections/record.md -->

## Map

<!-- @include: ../.fragments/language/collections/map.md -->

`getOrInsert(key, value)` returns a mutable reference to the value for `key`. The fallback expression is lazy and runs only when the key is absent.
