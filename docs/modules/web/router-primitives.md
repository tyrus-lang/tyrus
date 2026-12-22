---
title: params and location
description: Read route parameters and the current location reactively in tyrus:web.
---

# params and location

`params` and `location` give reactive access to the parameters of the matched route and to the current path, query, and fragment.

<SignatureBlock label="Signature">params(): Record&lt;string, string&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` returns the segments captured by the matched [`<Route>`](./route.md) as a `Record<string, string>`, keyed by segment name. Index it, `routeParams["id"]`, or use the map methods `get`, `has`, `keys`, and `size`; a missing segment reads as absent:

<!-- @include: ../../.fragments/modules/web/router-primitives/params.md -->

Every read goes to the current route, so an expression that reads `routeParams` inside JSX or an `effect` updates automatically when the URL changes.

## location

`location` returns a [`LocationInfo`](./types/locationinfo.md): `pathname` is the current route path, and `search()` and `hash()` return the query and the fragment. Import `LocationInfo` by name to read these members:

<!-- @include: ../../.fragments/modules/web/router-primitives/location.md -->

A read inside JSX or an `effect` subscribes to navigation, so the bindings above update when the location changes.

## useParams and useLocation

`useParams` and `useLocation` are other names for `params` and `location`, with the same signatures and the same reactive behavior.
