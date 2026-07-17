---
title: Syntax Overview
description: A short overview of the TypeScript-like syntax used by tyrus.
---

# Syntax Overview

tyrus keeps familiar TypeScript syntax where it does not weaken the language guarantees. The parser accepts a TypeScript-shaped surface, while semantic analysis applies native checks for initialization, nullability, ownership, and control flow.

## Variables

```tyrus
const name: string = "tyrus";
let count: i32 = 1;
```

`const` bindings are immutable after initialization. `let` bindings can be reassigned when the new value is compatible with the declared type.

## Functions

```tyrus
function add(left: i32, right: i32): i32 {
    return left + right;
}
```

Functions use explicit parameter and return types. A non-`void` function must return a value on every reachable path.

## Objects

```tyrus
interface User {
    id: i32;
    name: string;
}
```

Interfaces describe object shapes. Object literals are checked structurally against the declared fields.

## Modules

```tyrus
import { readFileSync } from "tyrus:fs";
```

Native runtime APIs are imported through stable `tyrus:*` module names when the surface is implemented.

## Safety Defaults

- Variables must be initialized before use.
- `null` is represented through optional types like `string?`.
- Non-Copy values follow ownership and move rules.

## Intentional TypeScript Differences

- tyrus does not depend on Node.js or the TypeScript compiler at runtime.
- Runtime APIs such as filesystem, HTTP, and future ECMAScript-shaped helpers are native runtime features.
- Optional values use familiar `T?`, `null`, `??`, and narrowing syntax instead of exposing Rust `Option<T>` directly.
- Some TypeScript-compatible syntax is parsed before it is fully lowered to native code; experimental pages call this out explicitly.
