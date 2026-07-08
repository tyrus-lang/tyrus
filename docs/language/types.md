---
title: Types
description: Overview of primitive, optional, object, array, tuple, union, and function types in rsts.
---

# Types

rsts uses TypeScript-shaped type annotations with native semantics enforced by the compiler.

## Primitive Types

Common primitives include `i32`, `i64`, `f32`, `f64`, `boolean`, `string`, `void`, `unknown`, and `never`.

## Optional Types

```rsts
const name: string? = getName();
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
