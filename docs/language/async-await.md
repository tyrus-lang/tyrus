---
title: Async and Await
description: Current language-level status of async functions, await expressions, and Promise<T> in tyrus.
---

# Async and Await

tyrus supports executable `async` functions, `await` expressions, native `Promise<T>` values, and structured rejection handling.

## Status

- `async function f(): Promise<T>` is accepted by the parser and checker.
- `await value` requires `value` to be `Promise<T>` and produces `T`.
- `Promise` is reserved for the native async result type; user imports, aliases, or declarations named `Promise` are rejected with `promise-native-shadow`.
- An async function may return a payload `T` or a native `Promise<T>`. A direct Promise return is adopted without an additional suspension and preserves fulfillment, rejection, cancellation, and payload ownership. The `no-unnecessary-await` lint offers a safe Quick Fix for redundant `return await promise`. The Language Server also offers a Quick Fix for adding `async` to an enclosing non-async function when the edit is deterministic.
- `Error` is the stable public rejection reason and exposes a readonly `message`; arbitrary rejection values are rejected by the checker.
- `AggregateError` exposes a stable `message` and an ordered readonly `errors: Error[]` list for aggregate failures.
- Async `try`/`catch`/`finally` handles rejected awaits and runs `finally` exactly once. A `catch` may contain repeated direct suspensions after either a synchronous throw or a suspending `try`. A `finally` may contain repeated direct suspensions after a directly suspending `try` or a `try` whose single `if` suspends in one or both branches. A successful asynchronous `finally` preserves a pending rejection, while a rejection from `finally` replaces it.
- The Language Server shows native hover, completion, and signature metadata for `Promise<T>`, `Error`, `AggregateError`, Promise combinators, and scheduled continuations.
- Code generation supports named async functions returning `Promise<void>` or `Promise<T>` when `T` is a supported value type, including explicit value returns and `return await` delegation.
- A parameterless `async function main(): Promise<void>` can suspend and resume at multiple top-level `await` expression statements, with ordinary statements before, between, and after them.
- A top-level binding such as `const value: T = await operation` transfers the fulfilled payload into the async frame and makes it available after resumption.
- A promise may be started first and awaited later (`const pending = load(); const value = await pending;`), an `async` closure held in a local may suspend inside its own body and capture values from the enclosing scope, and a suspension inside a `try` block may be discarded, bound (`const value = await promise;`) or assigned to an existing binding. A single `if` may suspend in either or both branches. When both branches suspend, each may discard its direct awaited value, bind it under a distinct branch-local name and continue using that binding, or assign it to the same existing binding; a frame discriminator resumes only the selected branch before both paths converge. Inside a `try`, rejection is handled by the local `catch` and `finally` runs once on every path.
- A `switch` may await its subject, arbitrarily composed case expressions with one or more suspensions, and multiple direct suspensions across its cases and `default`. Case expressions preserve left-to-right evaluation and short-circuiting, run sequentially, and stop after the first match; the subject is consumed once before dispatch, and each resumption preserves bypass, case-local bindings, fallthrough, `break`, rejection, and supported payload ownership. One suspending `switch` may appear directly inside an `if`, `while`, `do...while`, `for`, `for...of`, or a `try` whose handlers are synchronous. An `await` inside additional control flow in a case body remains an explicit `async-await-position-unsupported` error until general CFG lowering is available.
- An awaited payload widens into an optional binding: `const value: T? = await operation` stores the fulfilled payload as a present optional.
- A `throw` that no `catch` of the async function itself handles rejects the `Promise` the function returns, and the caller observes it through `await`. The rejection carries the `message` of a thrown `Error` or the thrown `string` itself. `throw await promise` follows the same path.
- An `if` condition may be a direct `await` or may contain one nested suspension that is evaluated first, as in `if ((await score()) > 0)`, before selecting and executing exactly one branch. Loop conditions support the same direct or first nested suspension. A short-circuiting guard may precede a loop suspension, as in `while (active && await next(index) < limit)`: the guard runs before the dependency is created on every iteration, and a false guard exits without calling or awaiting the dependency. A nested condition payload must be a Copy type because the condition consumes it without transferring ownership to a binding.
- Required Copy parameters, owned strings, native `Promise<T>` handles, optional parameters with supported Copy or owned payloads, arrays with Copy or string elements, Copy and string `rest` arrays, Copy and string array destructuring, Copy object destructuring, objects recursively composed of Copy, string, string-array, or other supported object fields, and defaulted or validated Copy parameters are persisted safely in the async frame before the first suspension. Temporary optional-widening boxes and any expression-owned nested fields are released after the callee clones the argument into its frame.
- Local bindings with supported value types, including numbers and booleans, can cross later suspension points and preserve assignments. Immutable and mutable strings can also cross suspensions when every value comes from a string literal or a string method that guarantees a newly allocated buffer. Immutable array literals with Copy elements or string-literal elements, fresh Copy-element results from non-mutating array methods, and owned `string.split` results are stored directly in the frame and preserve indexing after resumption. Mutable Copy-element arrays may be reassigned from fresh owned forms, and mutable string arrays may switch between string-literal arrays and owned `string.split` results. Immutable object literals may cross a suspension when every field is required and contains a Copy value, a string literal, or a string-literal array.
- Promise payloads are transferred once through `await`; owned strings, Copy arrays, string arrays, and objects recursively composed of supported fields are deeply cloned when required and receive typed runtime cleanup when discarded without consumption.
- A Promise cannot be discarded as a bare expression: `async-unused-promise` requires callers to await it, return it, or keep it for an explicit later await so asynchronous work cannot silently outlive the program boundary.
- Async frames are zero-initialized and use generated cleanup callbacks for retained dependencies, Promise handles, owned string locals, owned Copy-array buffers, deep cleanup of owned `string.split` elements, owned string parameters, optional Copy storage, and recursive deep clone/drop of supported object parameters. Promise payloads use generated type-specific destructors for supported nested objects. Mutable string slots carry an ownership bit so reassignment and frame destruction release each owned buffer exactly once without freeing static literals. Mutable Copy-array slots release the previous buffer before replacement and release the final buffer during frame destruction. Mutable string-array slots carry a cleanup mode so static elements receive shallow buffer cleanup and owned `string.split` elements receive deep cleanup on every replacement and final destruction. Supported object locals keep string literals static and release each nested string-array buffer once.
- Arbitrary function-returned strings without a proven ownership contract, awaited or compound assignments to mutable string frame slots, arrays returned by arbitrary functions, mutable Copy-array assignments without a proven fresh buffer, mutable string-array assignments outside string-literal arrays or `string.split`, indexed or in-place mutation of mutable string arrays, shallow-copy string-array methods, mutable or optional-field object locals, object fields with dynamic owned values, and other values without proven ownership are rejected semantically by `async-owned-local-unsupported`, with the primary range on the declaration, related information on the suspension, and actionable help. Capturing async closures use the equivalent `async-unsupported-capture` diagnostic. Unsupported nested or control-flow suspension positions and parameter forms also use stable analyzer diagnostics.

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

## Promise Library <Badge type="tip" text="Complete" />

The native public library includes `Promise.resolve`, `Promise.reject`, `Promise.all`, `Promise.race`, `Promise.allSettled`, `Promise.any`, `Promise.withResolvers`, `then`, `catch`, and `finally`. Generic type arguments are supported on method calls when inference is unavailable, as in `Promise.reject<i32>(error)` and `Promise.withResolvers<i32>()`.

<!-- @include: ../.fragments/language/async-await/promise-library.md -->

### Intentional differences

- Only native `Promise<T>` values are awaitable; external thenables are rejected with `async-external-thenable`.
- Rejections use `Error` or `AggregateError` instead of arbitrary values.
- Continuations are scheduled asynchronously, but tyrus does not claim JavaScript microtask ordering.
- Cooperative cancellation is available through `cancel<T>(promise, reason)` from `tyrus:tasks`; top-level `await` and Node.js interoperability are not part of v0.1.0.
- Native code generation currently accepts the async payload categories listed in the status section; unsupported owned payloads produce an explicit code-generation error instead of unsafe lowering.

## Runtime Status

Async and await remain experimental until the continuation IR, general owned-local cleanup, and asynchronous HTTP handlers pass the v0.1.0 release gates. Promise settlement is callback-driven without busy-wait. Aggregate operations preserve input order, retain losing inputs until settlement, apply checked allocation limits, and use the first settlement observed for races. Continuation callbacks are scheduled rather than invoked inline, returned Promises are flattened, and the complete v0.1.0 Promise library is executable.
