---
title: Type Resource
description: Asynchronous reactive data with loading and error state.
---

# Resource

`Resource<T>` represents an asynchronous reactive resource managed by `resource()`. Its callable accessor exposes the reactive `loading`, `error`, and `status` properties; `status` is `"pending"`, `"success"`, `"error"`, or `"cancelled"`. A fulfilled `Promise<Result<T, E>>` has status `"success"` even when its value is `Err`; inspect that `Result` separately. During refetch, the previous data remains readable while status is `"pending"`; after a rejected refetch it remains readable with status `"error"` and the latest rejection. Its fetcher receives an opaque `unknown` value that can be passed as an abort signal. The optional `initial` value is available while the first request is pending and remains available if that request rejects. `refetch` aborts the previous request when possible. Calling `cancel()` aborts the active request when supported, invalidates its result, sets `loading` to false and changes status to `"cancelled"` without treating cancellation as an error; a later `refetch()` starts a new request. Calling `mutate(value)` aborts the active request, stores `value`, clears the error, sets `loading` to false and `status` to `"success"`; results from the canceled request are ignored. After the owning scope is disposed, `cancel` and `mutate` are no-ops.

| Member | Type | Description |
|--------|------|-------------|
| `()` | `() => T` | Reads the latest resource value reactively. |
| `loading` | `boolean` | Whether the current request is pending. |
| `error` | `unknown?` | The latest rejected request error, if any. |
| `status` | `string` | `"pending"`, `"success"`, `"error"`, or `"cancelled"` for the current request. |
| `refetch` | `() => void` | Starts a new request and aborts the previous one when possible. |
| `cancel` | `() => void` | Cancels the active request and preserves the last committed value. |
| `mutate` | `(value: T) => void` | Commits a local value as successful data and cancels the active request when possible. |

Overlapping requests use latest-request-wins semantics, and results that settle after cancellation or after the owning reactive scope is disposed are ignored. Disposing the owner sends an abort signal when `AbortController` is available; a fetcher or network operation that ignores the signal may continue, but its result cannot update the disposed resource.



<!-- @include: ../../../.fragments/modules/web/types/resource.md -->
