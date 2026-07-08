---
title: Async and Await
description: Current language-level status of async functions, await expressions, and Promise<T> in rsts.
---

# Async and Await

rsts supports parsing and type checking for `async`, `await`, and `Promise<T>`.

## Status

- `async function f(): Promise<T>` is accepted by the parser and checker.
- `await value` requires `value` to be `Promise<T>` and produces `T`.
- Code generation currently rejects async constructs with an explicit diagnostic until async lowering and runtime execution are implemented.

## Example

```rsts
async function load(): Promise<i32> {
    return 42;
}
```
