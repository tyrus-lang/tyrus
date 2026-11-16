---
title: Suspense
description: Coordinate asynchronous resources and display fallback UI while loading in tyrus:web.
---

# Suspense

`<Suspense>` coordinates asynchronous resources created by `resource()` within child components, displaying a fallback UI until all pending asynchronous operations resolve.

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

1. During subtree initialization, any `resource()` calls notify the enclosing `<Suspense>` boundary.
2. The boundary tracks pending promises and displays the `fallback` UI while the pending count is greater than zero.
3. Once all asynchronous requests complete, the boundary displays the rendered component tree seamlessly.

Create the component that calls `resource()` as a child of `<Suspense>`, as in the example, so the boundary is active during resource creation. Its refetch requests are tracked too, and pending UI is shown again. When requests overlap, only the newest request may update the resource value or error; the earlier request receives an abort signal. Disposing the resource's owner aborts the active request and prevents later results from updating its signals. Fetchers that return `Promise<Result<T, WebError>>`, including `fetchJson` and `postJson`, resolve the resource with a `Result`; use `onfail` on the resource accessor to render a request failure. Existing zero-argument fetchers remain supported; declare one `unknown` parameter to pass the signal to `fetchJson`, `postJson`, or custom asynchronous work that supports cancellation. If `AbortController` is unavailable, the value passed to the fetcher has no signal and stale results are still ignored, but the operation cannot be canceled.

## Interface Reference

See [`SuspenseProps`](./types.md#suspenseprops) and [`Resource`](./types.md#resource) for full interface details.
