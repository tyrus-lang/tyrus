---
title: Type NavLinkProps
description: Destination and active class for `NavLink`.
---

# NavLinkProps

Properties accepted by [`NavLink`](../link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Base CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `activeClass` | `string?` | Class name applied when the route is active (defaults to `"active"`). |
| `exact` | `bool?` | Require an exact route match. |
| `target` | `string?` | Native anchor target. |
| `rel` | `string?` | Native relationship attribute. |
| `download` | `(string | bool)?` | Native download attribute. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `aria-current` | `string?` | Active state value; defaults to `"page"`. |
| `onClick` | `unknown?` | Optional click event handler. |
| `prefetch` | `bool?` | Prefetch a matching lazy route on pointer hover or keyboard focus when `true`. |



<!-- @include: ../../../.fragments/modules/web/types/navlinkprops.md -->
