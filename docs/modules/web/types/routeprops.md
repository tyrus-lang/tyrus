---
title: Type RouteProps
description: Path, rendered view, and route parameter data.
---

# RouteProps

Properties passed to [`Route`](../route.md) and received by route page components:

| Field | Type | Description |
|-------|------|-------------|
| `path` | `string` | The URL pattern to match. |
| `component` | `unknown?` | Optional component function to render. |
| `element` | `unknown?` | Optional JSX element to render. |
| `params` | `Record<string, string>?` | Dynamic parameters extracted from the URL, keyed by segment name. |



<!-- @include: ../../../.fragments/modules/web/types/routeprops.md -->
