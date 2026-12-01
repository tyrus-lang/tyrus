---
title: Type LinkProps
description: Destination and click behavior for `Link`.
---

# LinkProps

Properties accepted by [`Link`](../link.md):

| Field | Type | Description |
|-------|------|-------------|
| `to` | `string` | Target destination path. |
| `class` | `string?` | Optional CSS class name. |
| `className` | `string?` | Alias for `class`. |
| `target` | `string?` | Native anchor target. |
| `rel` | `string?` | Native relationship attribute. |
| `download` | `(string | bool)?` | Native download attribute. |
| `id` | `string?` | Native anchor identifier. |
| `title` | `string?` | Native anchor title. |
| `aria-label` | `string?` | Accessible name for the anchor. |
| `onClick` | `unknown?` | Optional click event handler. |
| `prefetch` | `bool?` | Prefetch a matching lazy route on pointer hover or keyboard focus when `true`. |



<!-- @include: ../../../.fragments/modules/web/types/linkprops.md -->
