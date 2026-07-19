---
title: Operators and Expressions
description: Numeric, logical, bitwise, ternary, pipeline, typeof, type assertions, spread, conversion, parsing, and process exit.
---

# Operators and Expressions

tyrus keeps familiar operators where the semantics can be checked statically and lowered to native code.

## Operator Groups

| Category | Operators |
| --- | --- |
| Arithmetic | `+` `-` `*` `/` `%` `**` |
| Unary | `-` `+` `++` `--` `!` `~` |
| Bitwise | `&` `|` `^` `~` `<<` `>>` `>>>` |
| Comparison | `>` `<` `>=` `<=` `===` `!==` |
| Logical | `&&` `||` |
| Ternary | `? :` |
| Assignment | `=` `+=` `-=` `*=` `/=` `%=` `**=` `&=` `|=` `^=` `<<=` `>>=` `>>>=` `&&=` `||=` `??=` |
| Null safety | `??` `?.` |
| Borrow | `&` `&mut` |

## Pipeline

```tyrus
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

Without `%`, the left value is inserted as the first argument of the right call. With `%`, the left value is inserted exactly at the topic position. The operator is compile-time sugar and has no runtime pipeline object.

Pipeline chains compose with closures and functional methods, making data transformations read top-to-bottom:

```tyrus
const sanitize = (input: string): string => input.trim().toLowerCase();
const slugify = (text: string): string => text.replace(" ", "-");
const validate = (slug: string): string => (slug.length > 0 ? slug : "untitled");

const title: string = "  Hello World  ";
const slug: string = title |> sanitize |> slugify |> validate;

console.log(slug); // "hello-world"
```

The topic token `%` is useful when a function needs the piped value in a position other than the first argument:

```tyrus
const log = (label: string, value: i64): void => {
    console.log(`${label}: ${value}`);
};

const result: void = 42 |> log("answer", %);
```

## Ternary

```tyrus
const label: string = score >= 90 ? "A" : "B";
```

The ternary condition must be `boolean` and both branches must have the same type.

## typeof

The `typeof` operator returns a `string` describing the native tyrus type of a value at runtime. Numeric types keep their native names instead of collapsing to JavaScript's `"number"`.

```tyrus
const t1: string = typeof 42;        // "i64"
const t2: string = typeof "hello";   // "string"
const t3: string = typeof true;      // "boolean"
const t4: string = typeof [1, 2];    // "i64[]"
const t5: string = typeof 3.14;      // "f64"
```

`typeof` can also be used as a type query.

```tyrus
const count: i32 = 42;
type CountType = typeof count;
const other: CountType = 7;
```

`typeof` comparisons narrow union values in control flow.

```tyrus
function print(value: string | i32): void {
    if (typeof value === "string") {
        console.log(value.length); // string length
    } else if (typeof value === "i32") {
        console.log(value + 1); // value + 1
    }
}
```

This works with enums as well — `typeof` returns the underlying representation:

```tyrus
enum Status: string {
    Active = "active",
    Inactive = "inactive",
}

const current: Status = Status.Active;
const kind: string = typeof current; // "string" — the enum's backing type
```

## Type Assertions

```tyrus
const value: i32 = 42;
const converted: f64 = value as f64;
const narrowed: u32 = 4294967295 as u32;
```

A numeric assertion preserves the value or aborts; it never wraps. The checks run in every profile, so a debug run predicts what the shipped binary does. Non-primitive assertions are identity casts and should be used carefully.

## Conversion and Parsing

```tyrus
const label: string = (42).toString();
const flag: string = String(true);
const parsedCount: i64? = parseInt("42 items");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing returns optional values instead of `NaN`, preserving null safety.

The annotation picks the parse width, mirroring Rust's `str::parse::<T>()`. `parseInt` narrows to any integer type and `parseFloat`/`Number` to `f32` or `f64`; with no annotation they stay `i64?` and `f64?`. Text whose value does not fit the target simply does not parse as that type, so the result is absence rather than a truncated value.

```tyrus
const port: i32? = parseInt("8080");
const overflowed: i32? = parseInt("9999999999");
const count: u32? = parseInt("-5");
const single: f32? = parseFloat("3.5");
```

A plain `as T` preserves the value or aborts; it never wraps around. What fits depends on the bounds of both types rather than on their widths, so a `u32` holds a value above `i32::MAX` while a negative number never fits a `u32`, not even one of the same width.

`as T?` is a fallible cast and follows the same rule, except that a value outside the range of `T` becomes absence instead of aborting, which is how a program recovers from one. A cast from a float to an integer truncates toward zero, and `NaN` yields absence.

```tyrus
const wide: i64 = 9999999999;
const narrowed = wide as i32?;                  // empty — does not fit an i32
const fits = 7 as i32?;                         // 7
const truncated = parseFloat("2.9") as i32?;    // 2
const unbounded = parseFloat("1e30") as i32?;   // empty
```

`as` converts between numbers; it never reinterprets a value as an unrelated type. An enum reads back as the primitive it is represented by, but nothing else crosses: a string is not a number, and one interface is not another even when their fields line up. A value of the target type has to be *built*, and asserting it instead is an error.

```tyrus
interface Loose {
    age: i32;
}

interface User {
    @min(18)
    age: i32;
}

const loose: Loose = { age: 1 };
const user: User = loose as User;   // [!code error]
```

```text
error[E0001]: validation failed for `age`
  --> src/main.tyr:10:32
   |
 6 |     @min(18)
   |           - minimum value is 18
 7 |     age: i32;
   |           --- field declared here
10 | const user: User = loose as User;
   |                                ^^^^ cannot assert `Loose` as `User`: field `age` value `1` fails `@min(18)`
   |
help: build the `User` through a validated constructor
```

This matters most where a type carries validators. A `User` is guaranteed to satisfy `@min(18)`, and that guarantee is what lets the rest of the program skip the check. A conversion that produced a `User` without running its validators would make the guarantee a lie, so it is rejected: build the `User` — and handle the `ValidationError` it may throw.

## Spread and Rest

The spread operator expands arrays and objects into individual elements or fields:

```tyrus
const first: i32[] = [1, 2, 3];
const second: i32[] = [4, 5, 6];
const merged: i32[] = [...first, ...second];

interface Config {
    host: string;
    port: i32;
}

const base: Config = { host: "localhost", port: 8080 };
const overrides: Partial<Config> = { port: 3000 };
const merged_config: Config = { ...base, ...overrides };
```

Rest parameters collect trailing arguments into an array:

```tyrus
const log = (level: string, ...messages: string[]): void => {
    for (const msg of messages) {
        console.log(`[${level}] ${msg}`); // "[info] server started", "[info] listening on port 3000"
    }
};

log("info", "server started", "listening on port 3000");
```
