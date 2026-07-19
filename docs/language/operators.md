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

## Ternary

```tyrus
const label: string = score >= 90 ? "A" : "B";
```

The ternary condition must be `boolean` and both branches must have the same type.

## typeof

The `typeof` operator returns a `string` describing the native tyrus type of a value at runtime. Numeric types keep their native names instead of collapsing to JavaScript's `"number"`.

```tyrus
const t1: string = typeof 42;
const t2: string = typeof "hello";
const t3: string = typeof true;
const t4: string = typeof [1, 2];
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
        console.log(value.length);
    } else if (typeof value === "i32") {
        console.log(value + 1);
    }
}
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

This matters most where a type carries validators. A `User` is guaranteed to satisfy `@min(18)`, and that guarantee is what lets the rest of the program skip the check. A conversion that produced a `User` without running its validators would make the guarantee a lie, so it is rejected: build the `User` — and handle the `ValidationError` it may throw.
