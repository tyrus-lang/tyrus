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
- The Language Server shows native hover for `Promise<T>` and planned completions for Promise static and instance methods.
- Code generation supports named async functions returning `Promise<void>` with required parameters that use supported value types.
- A parameterless `async function main(): Promise<void>` can suspend and resume at multiple top-level `await` expression statements, with ordinary statements before, between, and after them.
- Local bindings with supported value types, including numbers and booleans, can cross later suspension points and preserve assignments. Immutable string literals can also cross suspensions.
- Dynamic strings, arrays, objects, and other owned local values before a later suspension point are not supported yet and produce an explicit error.
- Async functions with parameters, non-void Promise payloads, nested suspension points, async closures, and explicit async value returns still produce unsupported-codegen errors.

## Example

<!-- @include: ../.fragments/language/async-await/async-main.md -->

## Runtime Status

Async and await remain experimental in v0.1.0. The executable subset is currently limited to `Promise<void>` functions with required value-type parameters, top-level suspension points in parameterless `async main`, supported value-type locals, and immutable string literals preserved across those suspensions.
