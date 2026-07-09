---
title: Types
description: Overview of primitive, optional, object, array, tuple, union, and function types in rsts.
---

# Types

rsts uses TypeScript-shaped type annotations with native semantics enforced by the compiler.

## Primitive Types

Common primitives include `i32`, `i64`, `f32`, `f64`, `boolean`, `string`, `void`, `unknown`, and `never`.

```rsts
const answer: i32 = 42;
const enabled: boolean = true;
const label: string = "rsts";
```

## Optional Types

```rsts
const name: string? = getName();
const label: string = name ?? "anonymous";
```

Optional values must be checked, narrowed, or explicitly handled before use.

## Object Types

```rsts
interface Account {
    id: i32;
    email: string;
}
```

Object literals are checked structurally against interface declarations.

## Arrays and Tuples

Arrays and tuples use TypeScript-shaped annotations and native checks.

```rsts
const scores: i32[] = [10, 20, 30];
const point: [i32, i32] = [10, 20];
```

## Function Types

Function signatures include parameter and return types.

```rsts
function double(value: i32): i32 {
    return value * 2;
}
```

## Status

The type checker is the source of truth for both CLI diagnostics and Language Server diagnostics. Some advanced TypeScript patterns may parse before they have complete native code generation.
