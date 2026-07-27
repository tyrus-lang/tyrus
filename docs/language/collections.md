---
title: Collections
description: Arrays, tuples, Record, Set, Map, functional methods, sorting, flattening, and native collection behavior.
---

# Collections

tyrus collections keep TypeScript-like syntax while using native memory layouts and static types.

## Arrays

<!-- @include: ../.fragments/language/collections/arrays-overview.md -->

Both `T[]` and `Array<T>` are accepted. Indexed reads and writes perform runtime bounds checks. Mutating methods require a `let` receiver. `length` follows the TypeScript API, while `capacity` is a read-only tyrus extension exposing reserved native storage.

::: warning Mutating methods require `let`
A `const` array is deeply immutable. Calling `push`, `sort`, `reverse`, or other mutating methods on a `const` array is a compile error.
:::

<!-- @include: ../.fragments/language/collections/const-mutate-error.md -->
<!-- @include: ../.fragments/language/collections/error-code-frame.md -->

## Functional Methods

### map

<!-- @include: ../.fragments/language/collections/functional-map.md -->

### filter

<!-- @include: ../.fragments/language/collections/functional-filter.md -->

### reduce

<!-- @include: ../.fragments/language/collections/functional-reduce.md -->

### reduceRight

<!-- @include: ../.fragments/language/collections/functional-reduceRight.md -->

### find

<!-- @include: ../.fragments/language/collections/functional-find.md -->

### findLast

<!-- @include: ../.fragments/language/collections/functional-findLast.md -->

### findIndex

<!-- @include: ../.fragments/language/collections/functional-findIndex.md -->

### findLastIndex

<!-- @include: ../.fragments/language/collections/functional-findLastIndex.md -->

### some

<!-- @include: ../.fragments/language/collections/functional-some.md -->

### every

<!-- @include: ../.fragments/language/collections/functional-every.md -->

### forEach

<!-- @include: ../.fragments/language/collections/functional-forEach.md -->

### flat

<!-- @include: ../.fragments/language/collections/functional-flat.md -->

### flatMap

<!-- @include: ../.fragments/language/collections/functional-flatMap.md -->

### sort

<!-- @include: ../.fragments/language/collections/functional-sort.md -->

### toSorted

<!-- @include: ../.fragments/language/collections/functional-toSorted.md -->

### toReversed

<!-- @include: ../.fragments/language/collections/functional-toReversed.md -->

### reverse

<!-- @include: ../.fragments/language/collections/functional-reverse.md -->

### slice

<!-- @include: ../.fragments/language/collections/functional-slice.md -->

Indexing with a `Range` is sugar for `.slice()`: `arr[a..b]` is `arr.slice(a, b)`, and every open-ended form works too — `arr[a..]`, `arr[..b]`, `arr[..=b]`, and the full-range `arr[..]`. Like `.slice()` itself, this always copies into a new array; tyrus arrays have no zero-copy borrowed-slice representation yet.

<!-- @include: ../.fragments/language/collections/range-slicing.md -->

### splitAt

<!-- @include: ../.fragments/language/collections/functional-splitAt.md -->

`splitAt` always returns two ordinary, dynamically-sized arrays (`[T[], T[]]`), never a fixed-size `[T; N]` pair — tyrus has no such type. `index` may equal the array's length, yielding an empty second half, but a larger index is a compile error when the array's length is statically known, and a runtime abort otherwise.

### count

<!-- @include: ../.fragments/language/collections/functional-count.md -->

`count()` returns the length; `count(value)` counts elements equal to `value`; `count(condition)` — a plain expression referencing exactly one identifier not already declared in the current scope — is promoted to an implicit per-element condition, sugar for `count((implicitParam): boolean => condition)` with no arrow function to write. An identifier that already resolves in scope is not free, so the expression is checked as an ordinary `count(value)` call instead — comparing its (constant) `boolean` result against the element type is a compile error naming the identifier that shadowed the implicit parameter. An expression referencing more than one undeclared identifier is also a compile error, since the sugar only ever introduces one implicit parameter.

### concat

<!-- @include: ../.fragments/language/collections/functional-concat.md -->

### join

<!-- @include: ../.fragments/language/collections/functional-join.md -->

### includes

<!-- @include: ../.fragments/language/collections/functional-includes.md -->

### indexOf

<!-- @include: ../.fragments/language/collections/functional-indexOf.md -->

### lastIndexOf

<!-- @include: ../.fragments/language/collections/functional-lastIndexOf.md -->

### splice

<!-- @include: ../.fragments/language/collections/functional-splice.md -->

`splice(start, deleteCount?, ...items)` mutates the receiver and returns a new array containing the removed elements. Negative starts count from the end, deletion is clamped to the available range, and inserted values must match the array element type.

### fill

<!-- @include: ../.fragments/language/collections/functional-fill.md -->

### copyWithin

<!-- @include: ../.fragments/language/collections/functional-copyWithin.md -->

### at

<!-- @include: ../.fragments/language/collections/functional-at.md -->

### keys

<!-- @include: ../.fragments/language/collections/functional-keys.md -->

### values

<!-- @include: ../.fragments/language/collections/functional-values.md -->

### entries

<!-- @include: ../.fragments/language/collections/functional-entries.md -->

### with

<!-- @include: ../.fragments/language/collections/functional-with.md -->

### Chaining

Functional methods chain into readable data pipelines:

<!-- @include: ../.fragments/language/collections/functional-chaining.md -->

## Tuples

<!-- @include: ../.fragments/language/collections/tuples.md -->

Tuples lower to native structs, not JavaScript arrays. Tuple indexes must be integer literals, so out-of-range access is a compile error.

A wildcard `_` in a destructuring position discards that element: it is still extracted and released like any other local, but declares no name the rest of the scope can read back, so a later `_` in the same pattern never collides with an earlier one. Reading `_` afterward is an ordinary undeclared-identifier error, the same as any other name that was never declared.

## Record, Set, and Map

### Record

<!-- @include: ../.fragments/language/collections/record.md -->

### Set

<!-- @include: ../.fragments/language/collections/set.md -->

### Map

<!-- @include: ../.fragments/language/collections/map.md -->
