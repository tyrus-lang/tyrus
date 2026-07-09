---
title: Operators and Expressions
description: Numeric, logical, bitwise, ternary, pipeline, typeof, type assertions, spread, conversion, parsing, and process exit.
---

# Operators and Expressions

rsts keeps familiar operators where the semantics can be checked statically and lowered to native code.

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

```rsts
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

Without `%`, the left value is inserted as the first argument of the right call. With `%`, the left value is inserted exactly at the topic position. The operator is compile-time sugar and has no runtime pipeline object.

## Ternary and Typeof

```rsts
const label: string = score >= 90 ? "A" : "B";
const typeName: string = typeof label;
type LabelType = typeof label;
```

The ternary condition must be `boolean` and both branches must have the same type. `typeof` returns native rsts type names at runtime and can also be used as a type query.

## Type Assertions

```rsts
const value: i32 = 42;
const converted: f64 = value as f64;
const wrapped: u32 = u64.MAX as u32;
```

Primitive numeric assertions follow LLVM conversion semantics. Non-primitive assertions are identity casts and should be used carefully.

## Conversion and Parsing

```rsts
const label: string = (42).toString();
const flag: string = String(true);
const port: i64? = parseInt("8080/tcp");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing returns optional values instead of `NaN`, preserving null safety.
