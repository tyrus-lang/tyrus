---
title: Types
description: Primitive, numeric, optional, object, array, tuple, union, and function types in tyrus.
---

# Types

tyrus uses TypeScript-shaped type annotations with native semantics enforced by the compiler. Values can often be inferred from initializers, but explicit annotations are encouraged at API boundaries and when numeric width matters.

::: tip Inference is local and predictable
`const answer = 42;` is inferred from the literal. Use `const answer: i64 = 42;` when the width is part of the contract.
:::

::: warning An object literal names its interface
Interfaces are nominal, so a literal states the interface it builds instead of having one guessed from its shape: `const user: User = { id: 1 };`. An unannotated object literal is an error whose `help:` names every interface with a matching shape, offered in the editor as a Quick Fix. Guessing by shape would make a file's meaning depend on every interface in the program.
:::

## Primitive Types

| Type | Use it for | Example |
|------|------------|---------|
| `boolean` | Truth values and branch conditions. | `const enabled: boolean = true;` |
| `i8` | Bytes and small signed values, one byte wide. | `const delta: i8 = -8;` |
| `i16` | Small signed values, two bytes wide. | `const offset: i16 = -1024;` |
| `i32` | Default signed integer for counters, IDs, and most arithmetic. | `const count: i32 = 42;` |
| `i64` | Large signed integers, timestamps, and persisted identifiers. | `const micros: i64 = 1720000000000;` |
| `i128` | Very large signed integer calculations. | `const ledger: i128 = 9000000000000000000;` |
| `isize` | Pointer-sized signed indexes and native-size values. | `const offset: isize = -1;` |
| `u8` | Bytes, protocol codes, and color channels. | `const red: u8 = 255;` |
| `u16` | Ports, code points, and two-byte protocol fields. | `const port: u16 = 8080;` |
| `u32` | Unsigned counters and sizes that fit in 32 bits. | `const size: u32 = 4096;` |
| `u64` | Large unsigned counters and identifiers. | `const sequence: u64 = 10000000000;` |
| `u128` | Very large unsigned integer calculations. | `const mask: u128 = 340282366920938463463374607431768211455;` |
| `usize` | Pointer-sized unsigned indexes, lengths, and capacities. | `const length: usize = names.length;` |
| `f32` | Compact floating-point values where precision tradeoffs are acceptable. | `const ratio: f32 = 0.75;` |
| `f64` | Default floating-point calculations. | `const total: f64 = 19.99;` |
| `f128` | Extended floating-point calculations and native min/max constants. | `const largest: f128 = f128.MAX;` |
| `char` | A single Unicode character, for iterating text one character at a time. | `const letter: char = 'A';` |
| `string` | Owned UTF-8 text. | `const label: string = "tyrus";` |
| `void` | Functions that do not return a value. | `function log(): void { console.log("ok"); }` |
| `unknown` | Values that must be narrowed before use. | `const payload: unknown = readInput();` |
| `never` | Code paths that do not return normally. | `function fail(message: string): never { throw message; }` |

## Numeric Types

Use signed integers (`i*`) when values can be negative. Use unsigned integers (`u*`) for bytes, sizes, protocol fields, and values that must never be negative. Use `f32`/`f64` for fractional values, not money or exact counters.

```tyrus
const inferredInteger = 42;
const inferredFloat = 3.14;
const explicitId: i64 = 42;
const byte: u8 = 255;
const price: f64 = 19.99;
```

::: warning Numeric width is part of the type
Passing an `i64` where an `i32` is expected requires an explicit narrowing conversion. The compiler rejects implicit narrowing because it can lose data.
:::

```tyrus
function takesI32(value: i32): void {
    console.log(value); // value
}

const large: i64 = 9000;
takesI32(large); // [!code error]
takesI32(large as i32);
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:6:12
   |
 4 | const large: i64 = 9000;
   |            --- expected because of this
 5 |
 6 | takesI32(large);
   |            ^^^^^ expected `i32`, found `i64`
   |
help: try converting the value: `large as i32`
```

## Numeric Constants

Numeric types expose `MIN` and `MAX` constants through type-name property syntax.

```tyrus
const lower: i64 = i64.MIN;
const upper: u128 = u128.MAX;
const largestFloat: f128 = f128.MAX;
```

Unsigned integer `MIN` is always zero. `isize` and `usize` are as wide as a pointer on the machine the program is built for, so their bounds are not fixed by the language: they expose no `MIN` or `MAX`, and a fixed-width type should be used when the limit itself matters.


::: warning An integer literal must fit its type
`const byte: u8 = 300;` is a compile error (`E0706`) anchored on the literal, never a value that wraps silently. The editor offers a quick fix that widens the type to the narrowest one holding the value.
:::
## Characters

A `char` holds exactly one Unicode character and is never inferred: it arrives through an annotation, and the value is written as a one-character literal. Text of any other length is a `string`.

```tyrus
const letter: char = 'A';
const emoji: char = '😀';
const upper: char = letter.toUpperCase();
const isLetter: boolean = letter.isAlphabetic();
const code: u32 = letter as u32;
const back: char = code as char;
const maybe: char? = 55296 as char?;
const letters: char[] = "héllo".chars();
```

The quotes carry no meaning — the annotation is what makes a value a `char` — but `tyrus fmt` writes a `char` with single quotes and a `string` with the configured quote style, so the two read differently at a glance.

`char` carries `toUpperCase`, `toLowerCase`, `isDigit`, `isAlphabetic`, `isAlphanumeric`, `isWhitespace` and `toString`. Case and classification follow Unicode's rules, not ASCII's, so `'ç'.toUpperCase()` is `'Ç'`. Converting an integer into a `char` is checked: a value that is not a Unicode character aborts, and `as char?` yields absence instead.

## Optional Types

`T?` represents a value that may be absent. tyrus has no `undefined` and no `null` value: absence is not a value, it is the state of a `T?` that has no value.

```tyrus
const name: string? = getName();
const label: string = name ?? "anonymous";
```

Because absence is not a value, you produce it in one of four ways: omit an optional field or optional parameter, write a bare `return;` in a function whose return type is `T?`, declare an optional binding without an initializer (`let x: T?;` starts empty), or call a native method that finds nothing (`array.find`). There is no `null` literal to write.

```tyrus
const findAccount = (found: boolean): Account? => {
    if (found) {
        return { id: 1 };
    }
    return; // absence, with no `null` value
};

let pending: i32?;          // starts empty
const size: usize? = pending?.length;
console.log(size ?? 0); // 0
```

Read members of an optional value with `?.`. The access short-circuits when the receiver is absent, and its result stays optional: `name?.length` is `usize?`, not `usize`.

```tyrus
const size: usize? = name?.length;
const shouted: string? = name?.toUpperCase();
console.log(size ?? 0); // 0
```

::: danger Handle optional values before use
Forced unwrap with `value!` is rejected by the compiler (`E0716`) because it can turn absence into a runtime failure. Narrow the value with `if (value)` or supply a fallback with `??`.
:::

Optional types compose with collections and function returns:

```tyrus
const findFirst = <T>(items: T[], predicate: (item: T) => boolean): T? => {
    for (const item of items) {
        if (predicate(item)) {
            return item;
        }
    }
    return;
};

const numbers: i32[] = [1, 2, 3, 4, 5];
const first: i32? = findFirst(numbers, n => n > 3);
console.log(first ?? -1); // 4

// Optional chaining through nested access
interface Company {
    ceo?: User;
}

const company: Company = {};
const ceoName: string? = company.ceo?.name;
console.log(ceoName ?? "no CEO"); // "no CEO"
```

## Object Types

```tyrus
interface Account {
    id: i64;
    email: string;
    displayName?: string;
}

const account: Account = {
    id: 1,
    email: "ada@example.com",
};
```

Object literals are checked structurally against interface declarations. Optional fields are accessed as optional values.

## Arrays and Tuples

```tyrus
const scores: i32[] = [10, 20, 30];
const point: [i32, i32] = [10, 20];
```

Arrays hold a repeated element type. Tuples hold a fixed shape with a known type per position.

## Function Types

```tyrus
function double(value: i32): i32 {
    return value * 2;
}

const predicate: (value: i32) => boolean = (value: i32): boolean => value > 10;
```

Function signatures include parameter and return types. The compiler uses those signatures for call checking, completion, hover, and signature help.

Function types compose with other type constructs:

```tyrus
type Callback = (result: string) => void;
type AsyncOp = (url: string) => Promise<string>;
type Predicate<T> = (value: T) => boolean;

const process = (items: i32[], predicate: Predicate<i32>): i32[] => {
    return items.filter(predicate);
};

const isEven = (n: i32): boolean => n % 2 === 0;
const evens: i32[] = process([1, 2, 3, 4, 5, 6], isEven);
```

Functions can be stored in arrays and maps, enabling callback registries and event systems:

```tyrus
type Handler = (message: string) => void;

const handlers: Record<string, Handler[]> = {};

const on = (event: string, handler: Handler): void => {
    if (handlers[event] === undefined) {
        handlers[event] = [];
    }
    handlers[event].push(handler);
};

on("error", (msg) => console.error(msg));
on("error", (msg) => logToFile(msg));
```
