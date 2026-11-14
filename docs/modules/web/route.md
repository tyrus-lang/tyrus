---
title: Route
description: Declare URL path patterns and associated view components.
---

# Route

`<Route>` declares a route pattern and assigns a component or virtual DOM element to render when the browser location matches the pattern.

<SignatureBlock label="Signature">Route(props: RouteProps): VNode</SignatureBlock>

`<Route>` is designed to be placed directly as a child of [`<Routes>`](./router.md).

## RouteProps

| Prop | Type | Description |
|------|------|-------------|
| `path` | `string` | The URL path pattern to match against (e.g. `"/"`, `"/users"`, `"/users/:id"`, or `"*"`). |
| `component` | `unknown?` | Component function to instantiate when the route is active. |
| `element` | `unknown?` | Component function or JSX element to render when active. |

## Path Patterns

### Exact Matching

```tyrus
<Route path="/" component={HomePage} />
<Route path="/dashboard" component={DashboardPage} />
```

### Dynamic Parameters

Use a leading colon (`:paramName`) to capture dynamic URL segments:

```tyrus
<Route path="/users/:id" component={UserProfilePage} />
```

Inside `UserProfilePage`, read the captured parameter via [`params()`](./router-primitives.md) or via the `params` prop from `RouteProps`:

```tyrus
import { RouteProps } from "tyrus:web";

export const UserProfilePage = ({ params }: RouteProps) => {
    return (
        <div>
            <h1>User Profile #{params.id}</h1>
        </div>
    );
};
```

### Wildcard Fallback

Use `*` to catch any route that did not match an earlier pattern, commonly used for 404 pages:

```tyrus
<Route path="*" component={NotFoundPage} />
```
