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
- Code generation executes the first native slice: a parameterless `async function main(): Promise<void>` without `await` or an explicit `return` is lowered to a pollable frame and run by the internal Tokio executor.
- Other async functions, explicit async returns, and `await` lowering still produce explicit unsupported-codegen errors instead of silently running synchronously.

## Example

<!-- @include: ../.fragments/language/async-await/async-main.md -->

## Runtime Status

Async and await remain experimental in v0.1.0. The runtime now has thread-safe promises, wake-driven suspension infrastructure, and a Tokio executor, but only the `async main` subset above is executable. Production code must not assume general async functions or `await` work until their lowering phases are complete.
