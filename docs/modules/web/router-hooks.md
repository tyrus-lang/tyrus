---
title: useParams and useLocation
description: Access dynamic route parameters and browser location in tyrus:web.
---

# useParams and useLocation

`useParams` and `useLocation` provide reactive access to URL route parameters, current pathname, search query, and hash fragments.

<SignatureBlock label="Signature">useParams(): Signal&lt;any&gt;
useLocation(): LocationInfo</SignatureBlock>

## useParams

`useParams` returns a reactive signal holding an object with the dynamic segments captured by the currently matched [`<Route>`](./route.md):

```tyrus
import { useParams } from "tyrus:web";

export const ItemDetail = () => {
    const params = useParams();

    return (
        <div>
            <h2>Item ID: {params().id}</h2>
        </div>
    );
};
```

Whenever the URL parameter changes, any expression reading `params()` updates automatically.

## useLocation

`useLocation` returns location accessors for inspecting the active URL:

```tyrus
import { useLocation } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = useLocation();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
