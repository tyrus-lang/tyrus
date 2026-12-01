---
title: params and location
description: Access dynamic route parameters and browser location via reactive signals in tyrus:web.
---

# params and location

`params` and `location` provide reactive access to URL route parameters, current pathname, search queries, and hash fragments using pure signals.

<SignatureBlock label="Signature">params(): Signal&lt;any&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` returns a reactive signal holding an object with dynamic segments captured by the currently matched [`<Route>`](./route.md):

```tyrus
import { params } from "tyrus:web";

export const ItemDetail = () => {
    const routeParams = params();

    return (
        <div>
            <h2>Item ID: {routeParams().id}</h2>
        </div>
    );
};
```

Whenever the URL parameter changes, any expression reading `routeParams()` updates automatically.

## location

`location` returns reactive accessors for inspecting the active URL:

```tyrus
import { location } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = location();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
