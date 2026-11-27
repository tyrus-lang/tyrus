---
title: Suspense
description: Coordinate asynchronous resources and display fallback UI while loading in tyrus:web.
---

# Suspense

`<Suspense>` coordinates resources created by `resource()` and Promises returned from descendant event handlers, effects, and `onMount` callbacks. It displays fallback UI while tracked work is pending. Nested boundaries track their own descendants; an inner resource does not keep an outer boundary pending.

<SignatureBlock label="Signature">&lt;Suspense fallback={fallbackNode}&gt;{children}&lt;/Suspense&gt;</SignatureBlock>

## Usage

Wrap asynchronous subtrees inside `<Suspense>` and supply a `fallback` element to show while data is being fetched:

```tyrus
import { Suspense, WebError, fetchJson, resource } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

const UserCardContent = () => {
    const [userResult] = resource((signal: unknown) => {
        return fetchJson<UserProfileData>("/api/user", signal);
    });
    const user: UserProfileData = userResult() onfail {
        return <p class="error">{user.message}</p>;
    };

    return (
        <div class="user-card">
            <h3>{user.name}</h3>
            <p>{user.role}</p>
        </div>
    );
};

export const UserCard = () => {
    return (
        <Suspense fallback={<p class="loading">Loading user profile...</p>}>
            <UserCardContent />
        </Suspense>
    );
};
```

## How It Works

1. During child initialization, `resource()` registers its initial request with the nearest `<Suspense>` boundary.
2. Returned Promises from descendant event handlers, effects, and `onMount` callbacks are also tracked, including operations started after the initial render. A rejected Promise returned from an effect is reported to the nearest `ErrorBoundary` and settles the `Suspense` operation.
3. The boundary displays `fallback` while any tracked operation is pending, then restores the existing child tree when all tracked operations settle. The child owner remains active while hidden so resources are not destroyed by the fallback transition; the fallback owner is disposed when it is removed, and the child owner is disposed when the boundary is removed.

Create the component that calls `resource()` as a child of `<Suspense>`, as in the example, so the boundary is active during resource creation. Its refetch requests are tracked too. Detached Promises that are neither returned from an event handler/effect/`onMount` callback nor registered through `resource()` cannot be observed by the boundary and must be handled explicitly. When requests overlap, only the newest request may update the resource value or error; the earlier request receives an abort signal. Calling `resource.mutate(value)` cancels the active request when possible, commits the local value as successful data, clears the error, and ignores any late result from the canceled request. Disposing the resource's owner sends an abort signal to the active request when `AbortController` is available and prevents later results from updating its signals. Fetchers that return `Promise<Result<T, WebError>>`, including `fetchJson` and `postJson`, resolve the resource with a `Result`; use `onfail` on the resource accessor to render a request failure. This is a fulfilled `Result::Err`, not a rejected Promise, so it settles the boundary normally and must be handled with `onfail` or `match`. Read `resource.status` as `"pending"`, `"success"`, `"error"`, or `"cancelled"` to render each state explicitly. Call `resource.cancel()` to stop the active request without reporting an error; the latest value remains readable, and `refetch()` can start another request. Refetch keeps the last successful value available while pending and after a failed request, so views can display stale data alongside a refresh indicator or error. Existing zero-argument fetchers remain supported; declare one `unknown` parameter to pass the signal to `fetchJson`, `postJson`, or custom asynchronous work that supports cancellation. If `AbortController` is unavailable, the value passed to the fetcher has no signal and stale results are still ignored, but the operation cannot be canceled.

## Interface Reference

See [`SuspenseProps`](./types.md#suspenseprops) and [`Resource`](./types.md#resource) for full interface details.
