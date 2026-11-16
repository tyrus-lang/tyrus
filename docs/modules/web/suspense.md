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
import { Suspense, resource, fetchJson } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

const UserCardContent = () => {
    const [user] = resource((): Promise<UserProfileData> => {
        return fetchJson<UserProfileData>("/api/user");
    });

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

Create the component that calls `resource()` as a child of `<Suspense>`, as in the example, so the boundary is active during resource creation. Its refetch requests are tracked too, and pending UI is shown again. When requests overlap, only the newest request may update the resource value or error; older completions are ignored. Disposing the resource's owner prevents later results from updating its signals, but it does not abort the underlying network request.

## Interface Reference

See [`SuspenseProps`](./types.md#suspenseprops) and [`Resource`](./types.md#resource) for full interface details.
