---
title: Collections
description: Arrays, tuples, Record, Set, Map, functional methods, sorting, flattening, and native collection behavior.
---

# Collections

tyrus collections keep TypeScript-like syntax while using native memory layouts and static types.

## Arrays

```tyrus
const names: string[] = ["Ada", "Linus"];
const first: string = names[0];
const count: usize = names.length;

let statuses: Array<i32> = [200, 201];
statuses[1] = 204;
statuses.push(202);

const successful: boolean = statuses.includes(200);
const page: i32[] = statuses.slice(0, 2);
const immutableReverse: i32[] = statuses.toReversed();
```

Both `T[]` and `Array<T>` are accepted. Indexed reads and writes perform runtime bounds checks. Mutating methods require a `let` receiver. `length` follows the TypeScript API, while `capacity` is a read-only tyrus extension exposing reserved native storage.

## Functional Methods

```tyrus
const values: i32[] = [1, 2, 3, 4];
const doubled: i32[] = values.map(value => value * 2);
const selected: i32[] = doubled.filter((value, index) => value > (index as i32));
const total: i32 = selected.reduce((sum, value) => sum + value, 0);
const found: i32? = selected.find(value => value === 8);
const expanded: i32[] = values.flatMap(value => [value, value * 10]);
```

Callbacks execute synchronously through a typed native closure ABI. Callback indexes are `usize`. `find` and `findLast` return `T?`; index variants return `-1` as `i64` when no element matches.

## Tuples

```tyrus
const point: [f64, f64] = [3.0, 4.0];
const [x, y] = point;
const pair: [i32, string] = [1, "one"];
```

Tuples lower to native structs, not JavaScript arrays. Tuple indexes must be integer literals, so out-of-range access is a compile error.

## Record, Set, and Map

```tyrus
let stock: Record<string, i32> = { apples: 3, pears: 5 };
stock["bananas"] = 12;
console.log(stock["oranges"] ?? 0);

let seen: Set<i32> = new Set([1, 2, 2, 3]);
seen.add(4);

let scores: Map<string, i32> = new Map<string, i32>();
scores.set("ada", 10);
console.log(scores.get("ada") ?? 0);
```

Open `Record<string, T>` is a runtime hash map and lookups return `T?`. `Set<T>` and `Map<K, V>` preserve insertion order and support JavaScript-like APIs backed by native hash structures.
