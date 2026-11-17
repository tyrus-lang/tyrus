---
title: Type VirtualForProps
description: Fixed-height window, stable key, and optional container settings for `<VirtualFor>`.
---

# VirtualForProps

Properties accepted by the fixed-height list virtualization component `<VirtualFor>`:

| Field | Type | Description |
|-------|------|-------------|
| `each` | `unknown` | An array or reactive accessor returning the collection. |
| `itemHeight` | `i32` | Positive fixed row height in pixels. |
| `height` | `i32` | Positive scroll viewport height in pixels. |
| `keyBy` | `string` | Own item property containing a unique string or finite numeric key. |
| `overscan` | `i32?` | Integer from 0 to 1000; extra rows rendered before and after the visible range, defaulting to 3. |
| `fallback` | `unknown?` | Optional content rendered when the collection is empty. |
| `className` | `string?` | Class applied to the scroll container. |
| `aria-label` | `string?` | Accessible label applied to the scroll container. |

The render callback receives `(item, originalIndex)`. Rows must keep the declared height; variable-height rows are not measured by this component.



<!-- @include: ../../../.fragments/modules/web/types/virtualforprops.md -->
