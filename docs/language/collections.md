---
title: Collections
description: Arrays, tuples, Record, Set, Map, functional methods, sorting, flattening, and native collection behavior.
---

# Collections

tyrus collections keep TypeScript-like syntax while using native memory layouts and static types.

## Arrays

<!-- @include: ../.fragments/language/collections/arrays-overview.md -->

Both `T[]` and `Array<T>` are accepted. Indexed reads and writes perform runtime bounds checks. Mutating methods require a `let` receiver. `length` follows the TypeScript API, while `capacity` is a read-only tyrus extension exposing reserved native storage.

### Arrays built by a run of `push`

A local array that starts empty and is filled by a straight run of `push` is compiled as the array literal it is equivalent to, which lets it live on the stack instead of the heap:

<!-- @include: ../.fragments/language/collections/push-run.md -->

The rewrite is exact — same elements, same order, same length — and the array still grows afterwards. It applies only while nothing can have observed the array in between: the run stops at the first statement that is not a `push` onto that array, an element that reads the array being built is never moved ahead of it, and a spread element disqualifies the run because it contributes an unknown number of elements. Element types are limited to those copied by value.

Nothing about this is visible in behaviour, only in how much the program allocates. Growing an array otherwise allocates even in a release build, since the growth is a call the optimizer cannot look inside.

### Bounds checks a loop already proved

Every indexed read and write is checked at run time, except where a surrounding loop already proved the check cannot fail. In the counting shape below the body is only reached when `i < values.length`, and nothing between that test and the element access can change either side of it, so the comparison the access would emit is the loop condition written a second time:

<!-- @include: ../.fragments/language/collections/counting-loop.md -->

The proof is deliberately narrow, because being wrong about it removes the only thing standing between a bad index and a read outside the buffer. A loop qualifies only when the counter is declared by its own `init` from a non-negative literal, the condition is exactly `counter < array.length`, the update only increases the counter by a constant, the array is a local, a parameter, or a `const` global nothing can grow, and, inside the body, the array is never used for anything but indexing and `length` while the counter is never written. Anything else keeps its check: a `push` in the body, an index other than the counter, a rebinding of either name, or a mention of either from inside a closure.

A check that is kept behaves exactly as it always did, naming the offending index and the array's length on stderr before exiting non-zero.

### Bounds checks a fixed table already proved

A loop is not the only thing that can settle an index. When a binding is declared `const` from an array literal, its element count is written in the source, and a literal index below that count is in range with no loop involved:

<!-- @include: ../.fragments/language/collections/fixed-table.md -->

The check for `PRIMES[2]` is dropped, and an index past the end is a compile error rather than a runtime one, `PRIMES[8]` is rejected with `E0606`, naming the valid range. What fixes the length is `const`, not the annotation: the binding cannot be reassigned, and a mutating method on it is rejected. `readonly const` is how a fixed table is normally written, but a plain `const` array literal proves the same thing.

The binding also has to be read and nothing else. Passing it to a function, capturing it in a closure, or calling any method on it ends the proof and the check stays, the same narrow rule the loop shape follows, and for the same reason.


::: warning Mutating methods require `let`
A `const` array is deeply immutable. Calling `push`, `sort`, `reverse`, or other mutating methods on a `const` array is a compile error.
:::

::: danger error
<!-- @include: ../.fragments/language/collections/const-mutate-error.md -->
:::

## Functional Methods

| Category | Methods |
| --- | --- |
| Iteration & Transformation | [`map()`](#map), [`filter()`](#filter), [`partition()`](#partition), [`reduce()`](#reduce), [`reduceRight()`](#reduceright), [`forEach()`](#foreach) |
| Windowing & Matrices | [`windows()`](#windows), [`scan()`](#scan), [`cartesianProduct()`](#cartesianproduct), [`zip()`](#zip), [`transpose()`](#transpose) |
| Deduplication & Grouping | [`unique()`](#unique), [`uniqueBy()`](#uniqueby), [`groupBy()`](#groupby) |
| Toggle | [`toggle()`](#toggle), [`toggleAll()`](#toggleall) |
| Search & Test | [`find()`](#find), [`findLast()`](#findlast), [`findIndex()`](#findindex), [`findLastIndex()`](#findlastindex), [`some()`](#some), [`every()`](#every), [`includes()`](#includes), [`equals()`](#equals), [`indexOf()`](#indexof), [`lastIndexOf()`](#lastindexof) |
| Flatten & Reorder | [`flat()`](#flat), [`flatMap()`](#flatmap), [`sort()`](#sort), [`toSorted()`](#tosorted), [`sortby()`](#sortby), [`sortedby()`](#sortedby), [`reverse()`](#reverse), [`rotate()`](#rotate), [`toReversed()`](#toreversed), [`random()`](#random), [`shuffle()`](#shuffle), [`sample()`](#sample) |
| Slicing | [`slice()`](#slice), [`splitAt()`](#splitat) |
| Aggregation | [`sum()`](#sum), [`product()`](#product), [`avg()`](#avg), [`sumBy()`](#sumby), [`avgBy()`](#avgby), [`count()`](#count), [`concat()`](#concat), [`join()`](#join) |
| Mutation | [`splice()`](#splice), [`fill()`](#fill), [`copyWithin()`](#copywithin) |
| Access & Iteration | [`first()`](#first), [`last()`](#last), [`at()`](#at), [`keys()`](#keys), [`values()`](#values), [`entries()`](#entries) |
| Immutable Copy | [`with()`](#with) |

### Iteration & Transformation

Predicate-based methods (`filter`, `partition`, `some`, `every`, `find`, `findLast`, `findIndex`, `findLastIndex`, `uniqueBy`, and `groupBy`) accept either an explicit arrow callback or an implicit expression such as `value > 2`; the element type is inferred from the receiver array.

#### `map()`

Creates a new array by applying a transformation callback to every element.

<SignatureBlock>map&lt;U&gt;(callback: (element: T, index?: i64) =&gt; U): U[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-map.md -->

#### `filter()`

Selects elements that satisfy a predicate.

<SignatureBlock>filter(predicate: (element: T) =&gt; boolean): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-filter.md -->

#### `partition()`

Splits the elements into two stable arrays according to a predicate. The first array contains matching elements; the second contains the remaining elements. The receiver is not mutated.

<SignatureBlock>partition(predicate: (element: T) =&gt; boolean): [T[], T[]]</SignatureBlock>

<SignatureBlock>partition(field: string): [T[], T[]]</SignatureBlock>

<SignatureBlock>partition(field: string, ...values: string[]): [T[], T[]]</SignatureBlock>

```tyrus
const values: i32[] = [1, 2, 3, 4];
const [evenValues, oddValues] = values.partition(value % 2 === 0);
console.log(evenValues); // [2, 4]
console.log(oddValues); // [1, 3]
console.log(values); // [1, 2, 3, 4]
```

Object arrays can use a boolean field name directly, or a string field followed by one or more matching values. Field names are checked against the element type at compile time.

<!-- @include: ../.fragments/language/collections/functional-partition-properties.md -->

An unknown field is rejected at compile time.

::: danger error
<!-- @include: ../.fragments/language/collections/functional-partition-error.md -->
:::

For more complex predicates, use an explicit arrow function. It can receive the element, its index, and the original array:

```tyrus
const readings: i32[] = [1, 2, 3, 4, 5, 6, 7, 8];
const [selected, remaining] = readings.partition((reading, index) => {
    return reading > 1 && index < 3;
});
console.log(selected); // [2, 3]
console.log(remaining); // [1, 4, 5, 6, 7, 8]
console.log(readings); // [1, 2, 3, 4, 5, 6, 7, 8]
```

`partition()` evaluates the predicate once per element and preserves the original order inside both output arrays. As with `count()`, a plain expression with exactly one free identifier is treated as an implicit per-element predicate; an explicit arrow function remains available for more complex cases. For memory safety, `T` must be `Copy`, `string`, or an object whose fields are `Copy` or `string`.

#### `reduce()`

Accumulates elements into a single value, from left to right.

<SignatureBlock>reduce&lt;U&gt;(callback: (accumulator: U, element: T) =&gt; U, initial: U): U</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-reduce.md -->

#### `reduceRight()`

Accumulates elements into a single value, from right to left.

<SignatureBlock>reduceRight&lt;U&gt;(callback: (accumulator: U, element: T) =&gt; U, initial: U): U</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-reduceRight.md -->

#### `forEach()`

Executes a callback for each element. The return value is discarded.

<SignatureBlock>forEach(callback: (element: T) =&gt; void): void</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-forEach.md -->

### Search & Test

#### `find()`

Returns the first element matching a predicate, or absence if none match.

<SignatureBlock>find(predicate: (element: T) =&gt; boolean): T?</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-find.md -->

#### `findLast()`

Returns the last element matching a predicate, or absence if none match.

<SignatureBlock>findLast(predicate: (element: T) =&gt; boolean): T?</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-findLast.md -->

#### `findIndex()`

Returns the index of the first matching element, or `-1`.

<SignatureBlock>findIndex(predicate: (element: T) =&gt; boolean): i64</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-findIndex.md -->

#### `findLastIndex()`

Returns the index of the last matching element, or `-1`.

<SignatureBlock>findLastIndex(predicate: (element: T) =&gt; boolean): i64</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-findLastIndex.md -->

#### `some()`

Checks if at least one element satisfies a condition.

<SignatureBlock>some(predicate: (element: T) =&gt; boolean): boolean</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-some.md -->

#### `every()`

Checks if all elements satisfy a condition.

<SignatureBlock>every(predicate: (element: T) =&gt; boolean): boolean</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-every.md -->

#### `includes()`

Checks if a specific value exists in the array.

<SignatureBlock>includes(value: T): boolean</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-includes.md -->

#### `equals()`

Compares two arrays element by element: the same length, the same elements, in the same order. `===` and `!==` do not compare arrays; the compiler reports `E0369` and points here.

<SignatureBlock>equals(other: T[]): boolean</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-equals.md -->

#### `indexOf()`

Returns the first index of a value, or `-1` if not found.

<SignatureBlock>indexOf(value: T, fromIndex?: i64): i64</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-indexOf.md -->

#### `lastIndexOf()`

Returns the last index of a value, or `-1` if not found.

<SignatureBlock>lastIndexOf(value: T, fromIndex?: i64): i64</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-lastIndexOf.md -->

### Windowing, Scanning, and Matrix Operations

#### `windows()`

`windows(size)` returns overlapping copies of `size` consecutive elements. The receiver is unchanged; `windows(0)` is rejected and a size greater than the array length returns an empty array.

```tyrus
const readings: i32[] = [2, 4, 6, 8];
const windows: i32[][] = readings.windows(3); // [[2, 4, 6], [4, 6, 8]]
console.log(windows);
```

#### `scan()`

`scan(initial, callback)` returns the initial accumulator followed by each accumulated value. The callback receives the accumulator and the current element, and the receiver is unchanged.

```tyrus
const values: i32[] = [2, 3, 4];
const totals: i32[] = values.scan(0, (total, value) => total + value); // [0, 2, 5, 9]
console.log(totals);
```

#### `cartesianProduct()`

`cartesianProduct(other)` returns pairs in lexicographic receiver/argument order. Either empty input produces an empty result, and the receiver is unchanged.

```tyrus
const left: i32[] = [1, 2];
const right: i32[] = [10, 20];
const pairs: [i32, i32][] = left.cartesianProduct(right); // [[1, 10], [1, 20], [2, 10], [2, 20]]
console.log(pairs);
```

#### `zip()`

`zip(other)` interleaves the receiver and the argument into an array of pairs, `(T, U)[]`, where `T` is the receiver element type and `U` is the argument element type. The result length equals both inputs, which must match; the source arrays are left unchanged.

```tyrus
const names: string[] = ["ana", "bia"];
const scores: i32[] = [30, 25];
try {
    const pairs: [string, i32][] = names.zip(scores); // [["ana", 30], ["bia", 25]]
    console.log(pairs);
} catch (error: ZipError) {
    console.log(error.code);
}
```

A length mismatch throws a recoverable `ZipError` (code `ERR_ARRAY_ZIP_MISMATCH`) instead of aborting, so the call must be covered by a `catch` or by a `throws ZipError` clause on the enclosing function:

```tyrus
const names: string[] = ["ana", "bia"];
const scores: i32[] = [30];
try {
    const pairs: [string, i32][] = names.zip(scores);
    console.log(pairs.length);
} catch (error: ZipError) {
    console.log(error.code); // ERR_ARRAY_ZIP_MISMATCH
}
```

#### `transpose()`

`transpose()` converts a rectangular matrix into columns. Empty matrices and matrices with zero-width rows return empty arrays; irregular rows fail before a partial result is produced.

```tyrus
const matrix: i32[][] = [[1, 2], [3, 4], [5, 6]];
const columns: i32[][] = matrix.transpose(); // [[1, 3, 5], [2, 4, 6]]
console.log(columns);
```

#### `unique()`

`unique()` returns the first occurrence of every distinct value in input order. It does not mutate the receiver and uses the native equality policy for strings and numbers.

```tyrus
const values: i32[] = [3, 1, 3, 2, 1];
const distinct: i32[] = values.unique(); // [3, 1, 2]
console.log(distinct);
```

#### `uniqueBy()`

`uniqueBy(selector)` keeps the first element for each distinct hashable key. The selector can be a field name for object elements, an explicit callback, or an implicit expression where the element is inferred automatically.

```tyrus
const values: i32[] = [1, 2, 3, 4, 5];
const oddAndEven: i32[] = values.uniqueBy(value => value % 2); // [1, 2]
const oddAndEvenImplicit: i32[] = values.uniqueBy(value % 2); // [1, 2]
console.log(oddAndEven);
```

#### `groupBy()`

`groupBy(selector)` creates a map from each hashable key to an array of elements in their original order. The selector can be a field name for object elements, an explicit callback, or an implicit expression where the element is inferred automatically. The first implementation requires Copy elements so each group owns its values safely.

```tyrus
const values: i32[] = [1, 2, 3, 4];
const groups: Map<i32, i32[]> = values.groupBy(value => value % 2); // { 1: [1, 3], 0: [2, 4] }
const groupsImplicit: Map<i32, i32[]> = values.groupBy(value % 2); // { 1: [1, 3], 0: [2, 4] }
console.log(groups.keys());
```

### Flatten & Reorder

#### `flat()`

Flattens nested arrays by one level.

<SignatureBlock>flat(): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-flat.md -->

#### `flatMap()`

Maps each element to an array, then flattens the result by one level.

<SignatureBlock>flatMap&lt;U&gt;(callback: (element: T) =&gt; U[]): U[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-flatMap.md -->

#### `sort()`

Sorts the array in place using a comparison function.

<SignatureBlock>sort(compare?: (left: T, right: T) =&gt; i32): this</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-sort.md -->

#### `toSorted()`

Returns a new sorted copy without mutating the original.

<SignatureBlock>toSorted(compare?: (left: T, right: T) =&gt; i32): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-toSorted.md -->

#### `sortBy()`

Sorts an array in place by a statically resolved field. The key must be a string literal naming a numeric, boolean, character, or string field. The optional second argument controls the order: it defaults to ascending and accepts `"desc"` for descending order.

<SignatureBlock>sortBy(key: keyof T, order?: "asc" | "desc"): this</SignatureBlock>

```tyrus
interface Score {
    name: string;
    points: i32;
}

let scores: Score[] = [
    { name: "Ada", points: 30 },
    { name: "Grace", points: 10 },
    { name: "Linus", points: 20 },
];
scores.sortBy("points"); // [{ name: "Grace", points: 10 }, { name: "Linus", points: 20 }, { name: "Ada", points: 30 }]
scores.sortBy("points", "desc"); // [{ name: "Ada", points: 30 }, { name: "Linus", points: 20 }, { name: "Grace", points: 10 }]
```

The field is resolved at compile time, so the generated stable merge-sort loop reads the field directly without runtime reflection. `sortBy()` requires a mutable `let` receiver and runs in `O(n log n)` time with `O(n)` auxiliary space.

#### `sortedBy()`

Returns a sorted copy by a statically resolved field and leaves the receiver unchanged. Its optional second argument defaults to ascending and accepts `"desc"` for descending order. The first version requires the element fields to be `Copy`, preventing an unsafe shallow copy of owned values. It uses stable `O(n log n)` merge sort with `O(n)` auxiliary space.

<SignatureBlock>sortedBy(key: keyof T, order?: "asc" | "desc"): T[]</SignatureBlock>

```tyrus
interface Coordinate {
    x: i32;
    y: i32;
}

const points: Coordinate[] = [
    { x: 3, y: 9 },
    { x: 1, y: 4 },
    { x: 2, y: 7 },
];
const byX: Coordinate[] = points.sortedBy("x"); // [{ x: 1, y: 4 }, { x: 2, y: 7 }, { x: 3, y: 9 }]
const byYDesc: Coordinate[] = points.sortedBy("y", "desc"); // [{ x: 3, y: 9 }, { x: 2, y: 7 }, { x: 1, y: 4 }]
```

#### `reverse()`

Reverses the array in place.

<SignatureBlock>reverse(): this</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-reverse.md -->

#### `rotate()`

Rotates the array in place. Positive amounts rotate to the left; negative amounts rotate to the right. The amount is normalized by the array length, and empty or single-element arrays are unchanged.

<SignatureBlock>rotate(amount: i64): this</SignatureBlock>

```tyrus
let values: i32[] = [1, 2, 3, 4, 5];
values.rotate(2); // [3, 4, 5, 1, 2]
values.rotate(-1); // [2, 3, 4, 5, 1]
```

`rotate()` requires a mutable `let` receiver and runs in `O(n)` time with `O(1)` auxiliary space, without allocating a second array.

#### `toReversed()`

Returns a new reversed copy without mutating the original.

<SignatureBlock>toReversed(): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-toReversed.md -->

#### `random()`

Returns a uniformly selected `T`. An empty array aborts at runtime.

<SignatureBlock>random(): T</SignatureBlock>

```tyrus
const fruits = ["grape", "banana", "orange", "strawberry"];
const chosen = fruits.random();
print(chosen); // "orange"
```

::: danger error
```tyrus
const fruits: string[] = [];
const chosen = fruits.random(); // [!code error]
```

```text
error[E0606]: array.random requires at least 1 element(s), found 0
 --> src/main.tyr:2:16
  |
2 | const chosen = fruits.random();
  |                ^^^^^^ array.random requires a non-empty array
```
:::

#### `shuffle()`

Returns a new uniformly shuffled array without mutating the receiver. Arrays with fewer than two elements abort at runtime.

<SignatureBlock>shuffle(): T[]</SignatureBlock>

```tyrus
const fruits = ["grape", "banana", "orange", "strawberry"];
const shuffled = fruits.shuffle();
print(shuffled); // ["banana", "strawberry", "grape", "orange"]
```

::: danger error
```tyrus
const value = [1];
const shuffled = value.shuffle(); // [!code error]
```

```text
error[E0606]: array.shuffle requires at least 2 element(s), found 1
 --> src/main.tyr:2:18
  |
2 | const shuffled = value.shuffle();
  |                  ^^^^^ array.shuffle requires at least two elements
```
:::

#### `sample()`

Returns a new array with `count` uniformly selected elements. `count` must be between `1` and the receiver length, inclusive. Without options, source positions do not repeat. `{ repeat: true }` permits repeated positions but does not guarantee them.

<SignatureBlock>sample(count: usize, options?: { repeat?: boolean }): T[]</SignatureBlock>

```tyrus
const teams = ["Arsenal", "Barcelona", "Bayern Munich", "Inter Milan"];
const distinct = teams.sample(2);
const independent = teams.sample(2, { repeat: true });
print(distinct); // ["Bayern Munich", "Barcelona"]
print(independent); // ["Inter Milan", "Inter Milan"]
```

::: danger error
```tyrus
const teams = ["Arsenal", "Barcelona", "Bayern Munich"];
const none = teams.sample(0); // [!code error]
```

```text
error[E0606]: sample count 0 is out of bounds: valid counts are 1 to 3 (length 3)
 --> src/main.tyr:2:27
  |
2 | const none = teams.sample(0);
  |                           ^ sample count must be at least 1
```
:::

::: danger error
```tyrus
const teams = ["Arsenal", "Barcelona", "Bayern Munich"];
const tooMany = teams.sample(4); // [!code error]
```

```text
error[E0606]: sample count 4 is out of bounds: valid counts are 1 to 3 (length 3)
 --> src/main.tyr:2:30
  |
2 | const tooMany = teams.sample(4);
  |                              ^ sample count exceeds the array length
```
:::

### Slicing

#### `slice()`

Extracts a copy of a contiguous subarray.

<SignatureBlock>slice(start?: i64, end?: i64): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-slice.md -->

Indexing with a `Range` is sugar for `.slice()`: `arr[a..b]` is `arr.slice(a, b)`, and every open-ended form works too, `arr[a..]`, `arr[..b]`, `arr[..=b]`, and the full-range `arr[..]`. Like `.slice()` itself, this always copies into a new array; tyrus arrays have no zero-copy borrowed-slice representation yet.

<!-- @include: ../.fragments/language/collections/range-slicing.md -->

#### `splitAt()`

Splits the array into two arrays at a given index.

<SignatureBlock>splitAt(index: i64): [T[], T[]]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-splitAt.md -->

`splitAt` always returns two ordinary, dynamically-sized arrays (`[T[], T[]]`), never a fixed-size `[T; N]` pair, tyrus has no such type. `index` may equal the array's length, yielding an empty second half, but a larger index is a compile error when the array's length is statically known, and a runtime abort otherwise.

### Aggregation

#### `count()`

Returns the length, or counts occurrences of a value or predicate match.

<SignatureBlock>count(value?: T | (element: T) =&gt; boolean): i64</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-count.md -->

`count()` returns the length; `count(value)` counts elements equal to `value`; `count(condition)`, a plain expression referencing exactly one identifier not already declared in the current scope, is promoted to an implicit per-element condition, sugar for `count((implicitParam): boolean => condition)` with no arrow function to write. An identifier that already resolves in scope is not free, so the expression is checked as an ordinary `count(value)` call instead, comparing its (constant) `boolean` result against the element type is a compile error naming the identifier that shadowed the implicit parameter. An expression referencing more than one undeclared identifier is also a compile error, since the sugar only ever introduces one implicit parameter.

#### `sum()`

Returns the sum of all numeric elements using the array's element type. An empty numeric array returns that type's zero value.

<SignatureBlock>sum(): T</SignatureBlock>

```tyrus
const values: i32[] = [2, 3, 4];
const total = values.sum(); // inferred as i32
console.log(total); // 9

const empty: i32[] = [];
console.log(empty.sum()); // 0
```

`sum()` is rejected for non-numeric element types and is compiled as a direct native loop without a callback or per-element runtime dispatch.

#### `product()`

Returns the product of all numeric elements using the array's element type. An empty numeric array returns that type's one value.

<SignatureBlock>product(): T</SignatureBlock>

```tyrus
const values: i32[] = [2, 3, 4];
const product = values.product(); // inferred as i32
console.log(product); // 24

const empty: i32[] = [];
console.log(empty.product()); // 1
```

`product()` follows the same numeric-type and native-loop rules as `sum()`.

#### `avg()`

Returns the arithmetic average of numeric elements. Integer, `f32`, and `f64` arrays return `f64?`; `f128` arrays return `f128?`. An empty array produces absence.

<SignatureBlock>avg(): f64? | f128?</SignatureBlock>

```tyrus
const values: i32[] = [2, 3, 4];
const average = values.avg(); // inferred as f64?
console.log(average ?? 0.0); // 3.0

const empty: i32[] = [];
console.log(empty.avg() ?? 0.0); // 0.0
```

The optional result must be handled with `??`, narrowing, or another valid optional operation before direct numeric use.

#### `sumBy()`

Returns the sum of a numeric field across all elements. The key must be a string literal naming a numeric field.

<SignatureBlock>sumBy(key: string): T[K]</SignatureBlock>

```tyrus
interface Item {
    name: string;
    quantity: i32;
    price: f64;
}

const items: Item[] = [
    { name: "Widget", quantity: 3, price: 25.0 },
    { name: "Gadget", quantity: 1, price: 99.99 }
];

const totalQuantity = items.sumBy("quantity"); // 4 (i32)
const totalPrice = items.sumBy("price");       // 124.99 (f64)
```

#### `avgBy()`

Returns the arithmetic average of a numeric field across all elements. The key must be a string literal naming a numeric field. Always returns `f64?` (or `f128?` for `f128` fields).

<SignatureBlock>avgBy(key: string): f64? | f128?</SignatureBlock>

```tyrus
const items: Item[] = [
    { name: "Widget", quantity: 3, price: 25.0 },
    { name: "Gadget", quantity: 1, price: 99.99 }
];

const avgPrice = items.avgBy("price"); // 62.495 (f64?)
```

#### `concat()`

Merges two arrays into a new one.

<SignatureBlock>concat(...items: (T | T[])[]): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-concat.md -->

#### `join()`

Joins all elements into a single string using a separator.

<SignatureBlock>join(separator: string): string</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-join.md -->

### Mutation

#### `splice()`

Removes, replaces, or inserts elements in place.

<SignatureBlock>splice(start: i64, deleteCount?: i64, ...items: T[]): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-splice.md -->

`splice(start, deleteCount?, ...items)` mutates the receiver and returns a new array containing the removed elements. Negative starts count from the end, deletion is clamped to the available range, and inserted values must match the array element type.

#### `fill()`

Replaces all elements with a fixed value.

<SignatureBlock>fill(value: T): this</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-fill.md -->

#### `copyWithin()`

Copies a contiguous section of the array to another position in the same array.

<SignatureBlock>copyWithin(target: i64, start: i64, end?: i64): this</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-copyWithin.md -->

### Access & Iteration

#### `first()`

Returns the first element as `T?`. An empty array produces absence. The type annotation is optional: when `values` is `i32[]`, tyrus infers `i32?` automatically. `Optional<i32>` is the equivalent explicit spelling.

<SignatureBlock>first(): T?</SignatureBlock>

```tyrus
const values: i32[] = [10, 20, 30];
const firstValue = values.first(); // inferred as i32?
const explicitFirst: Optional<i32> = values.first();

if (firstValue) {
    console.log(firstValue + 1); // 11
}

const firstOrDefault: i32 = firstValue ?? 0;
console.log(firstOrDefault);

const empty: i32[] = [];
console.log(empty.first() ?? -1); // -1
```

`T?` is intentional: `first()` returns one value, not a collection, and remains `O(1)` without allocating an empty result array. Direct use as `i32` is rejected until an `if`, `??`, ternary, optional chaining, or another valid narrowing operation handles absence.

#### `last()`

Returns the last element as `T?`. An empty array produces absence, and tyrus infers the optional element type automatically when the annotation is omitted.

<SignatureBlock>last(): T?</SignatureBlock>

```tyrus
const values: i32[] = [10, 20, 30];
const lastValue = values.last(); // inferred as i32?
const explicitLast: Optional<i32> = values.last();

const lastOrDefault: i32 = lastValue ? lastValue : 0;
console.log(lastOrDefault);

const empty: i32[] = [];
console.log(empty.last() ?? -1); // -1
```

`last()` follows the same absence and narrowing rules as `first()`, while reading the final element in `O(1)` without allocating a result array.

#### `at()`

Returns the element at an index, supporting negative indexing from the end.

<SignatureBlock>at(index: i64): T</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-at.md -->

#### `keys()`

Returns an iterator over the array indices.

<SignatureBlock>keys(): Iterable&lt;i64&gt;</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-keys.md -->

#### `values()`

Returns an iterator over the array values.

<SignatureBlock>values(): Iterable&lt;T&gt;</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-values.md -->

#### `entries()`

Returns an iterator over index-value pairs.

<SignatureBlock>entries(): Iterable&lt;[i64, T]&gt;</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-entries.md -->

### Immutable Copy

#### `with()`

Returns a new array with a single element replaced at a given index.

<SignatureBlock>with(index: i64, value: T): T[]</SignatureBlock>

<!-- @include: ../.fragments/language/collections/functional-with.md -->

### Toggle

#### `toggle()`

Adds an element to the array if it is not present, and removes it if it is present, returning a new array and never mutating the receiver.

<SignatureBlock>toggle(item: T): T[]</SignatureBlock>

<SignatureBlock>toggle(item: T, key: string): T[]</SignatureBlock>

```tyrus
const values: i32[] = [1, 2, 3];
console.log(values.toggle(4)); // [1, 2, 3, 4]
console.log(values.toggle(2)); // [1, 3]
console.log(values); // [1, 2, 3]
```

When a `key` field name is given, matching is done by that field instead of by the element as a whole. The field must exist on the element type.

```tyrus
interface Pet {
    name: string;
    age: i32;
}

const pets: Pet[] = [
    { name: "rex", age: 2 },
    { name: "mia", age: 5 },
];
const adopted: Pet[] = pets.toggle({ name: "rex", age: 99 }, "name");
console.log(adopted.length); // 1
```

#### `toggleAll()`

Applies the same add-or-remove behavior to every element of the argument array, preserving order. Mutates nothing.

<SignatureBlock>toggleAll(items: T[]): T[]</SignatureBlock>

```tyrus
const values: i32[] = [1, 2, 3];
console.log(values.toggleAll([2, 4])); // [1, 3, 4]
```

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

`getOrInsert(key, value)` returns a mutable reference to the value for `key`. The fallback expression is lazy and runs only when the key is absent.
