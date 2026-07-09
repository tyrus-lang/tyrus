---
title: Async and Await
description: Current language-level status of async functions, await expressions, and Promise<T> in rsts.
---

# Async and Await

rsts supports parsing and type checking for `async`, `await`, and `Promise<T>`.

## Status

- `async function f(): Promise<T>` is accepted by the parser and checker.
- `await value` requires `value` to be `Promise<T>` and produces `T`.
- `Promise` is reserved for the native async result type; user imports, aliases, or declarations named `Promise` are rejected with `promise-native-shadow`.
- The Language Server offers Quick Fixes for redundant `return await` and for adding `async` to an enclosing non-async function when the edit is deterministic.
- The Language Server shows native hover for `Promise<T>` and planned completions for JavaScript-style Promise static and instance methods.
- Code generation currently rejects async constructs with an explicit diagnostic until async lowering and runtime execution are implemented.

## Example

```rsts
async function load(): Promise<i32> {
    return 42;
}
```

## Runtime Status

Async and await are experimental in v0.1.0 documentation. They are documented here so users understand the syntax direction, but production examples should not depend on native async lowering until the runtime work is complete.
