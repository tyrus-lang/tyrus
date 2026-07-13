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
- Code generation supports named async functions returning `Promise<void>` or `Promise<T>` when `T` is a supported value type, including explicit value returns and `return await` delegation.
- A parameterless `async function main(): Promise<void>` can suspend and resume at multiple top-level `await` expression statements, with ordinary statements before, between, and after them.
- Local bindings with supported value types, including numbers and booleans, can cross later suspension points and preserve assignments. Immutable string literals can also cross suspensions.
- Dynamic strings, arrays, objects, and other owned local values before a later suspension point are not supported yet and produce an explicit error.
- A Promise cannot be discarded as a bare expression: `async-unused-promise` requires callers to await it, return it, or keep it for an explicit later await so asynchronous work cannot silently outlive the program boundary.
- Owned Promise payloads, nested suspension points, and async closures still produce explicit unsupported-codegen errors.

## Example

<!-- @include: ../.fragments/language/async-await/async-main.md -->

## Runtime Status

Async and await remain experimental in v0.1.0. The executable subset supports named functions with required value-type parameters, `Promise<void>` and supported value-type payloads, top-level suspension points, explicit value returns, `return await`, supported value-type locals, and immutable string literals preserved across suspensions.
