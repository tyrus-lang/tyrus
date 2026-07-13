---
title: Async and Await
description: Current language-level status of async functions, await expressions, and Promise<T> in rsts.
---

# Async and Await

rsts supports executable `async` functions, `await` expressions, native `Promise<T>` values, and structured rejection handling.

## Status

- `async function f(): Promise<T>` is accepted by the parser and checker.
- `await value` requires `value` to be `Promise<T>` and produces `T`.
- `Promise` is reserved for the native async result type; user imports, aliases, or declarations named `Promise` are rejected with `promise-native-shadow`.
- The Language Server offers Quick Fixes for redundant `return await` and for adding `async` to an enclosing non-async function when the edit is deterministic.
- `Error` is the stable public rejection reason and exposes a readonly `message`; arbitrary rejection values are rejected by the checker.
- `AggregateError` exposes a stable `message` and an ordered readonly `errors: Error[]` list for aggregate failures.
- Async `try`/`catch`/`finally` handles rejected awaits and runs `finally` once on the supported paths.
- The Language Server shows native hover, completion, and signature metadata for `Promise<T>`, `Error`, `AggregateError`, Promise combinators, and scheduled continuations.
- Code generation supports named async functions returning `Promise<void>` or `Promise<T>` when `T` is a supported value type, including explicit value returns and `return await` delegation.
- A parameterless `async function main(): Promise<void>` can suspend and resume at multiple top-level `await` expression statements, with ordinary statements before, between, and after them.
- Local bindings with supported value types, including numbers and booleans, can cross later suspension points and preserve assignments. Immutable string literals can also cross suspensions.
- Promise payloads are transferred once through `await`; supported owned strings and arrays have runtime cleanup when discarded without consumption.
- A Promise cannot be discarded as a bare expression: `async-unused-promise` requires callers to await it, return it, or keep it for an explicit later await so asynchronous work cannot silently outlive the program boundary.
- Dynamic owned locals that must remain live across a suspension, nested suspension points, and some async closures still produce explicit unsupported-codegen errors.

## Promise Foundations <Badge type="tip" text="Complete" />

- [x] Rejections and cancellations propagate through `await`.
- [x] Async `try`/`catch`/`finally` preserves the error and executes `finally` once.
- [x] Native `Error` and ordered `AggregateError` provide stable rejection reasons.
- [x] Owned payloads transfer once and supported discarded payloads receive deep cleanup.
- [x] Aggregate payload arrays preserve ownership without shallow copies or double-free.
- [x] Losing inputs in `race` and `any` remain retained safely until settlement.
- [x] `all`, `allSettled`, `any`, and `race` have deterministic ordering rules.
- [x] External thenables are rejected with a stable diagnostic.
- [x] Continuation callbacks are scheduled and never execute inline during settlement.
- [x] Continuations flatten returned Promises.
- [x] Aggregate operations validate limits and allocation overflow before reserving memory.
- [x] Runtime tests cover settlement, rejection, concurrency, waiters, ordering, cleanup, empty inputs, early disposal, and absence of busy-wait.
- [x] The Language Server exposes the shared types, hover, completion, signature help, diagnostics, and applicable Quick Fixes.
- [x] README, localized documentation, and the executable example are synchronized.

## Example

<!-- @include: ../.fragments/language/async-await/async-main.md -->

## Runtime Status

Async and await remain experimental in v0.1.0. Promise settlement is callback-driven without busy-wait. Aggregate operations preserve input order, retain losing inputs until settlement, apply checked allocation limits, and use the first settlement observed for races. Continuation callbacks are scheduled rather than invoked inline, and returned Promises are flattened. The full public method surface remains gated by the Promise-library phase even though these runtime foundations and editor signatures are available.
