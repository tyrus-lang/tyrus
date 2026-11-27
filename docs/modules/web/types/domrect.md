---
title: Type DomRect
description: Element bounds relative to the viewport.
---

# DomRect

Represents element bounding rectangle coordinates and dimensions returned by `getElementRect`:

| Field | Type | Description |
|-------|------|-------------|
| `x` | `f64` | Horizontal position of the element origin relative to the viewport. |
| `y` | `f64` | Vertical position of the element origin relative to the viewport. |
| `width` | `f64` | Total layout width of the element in pixels. |
| `height` | `f64` | Total layout height of the element in pixels. |
| `top` | `f64` | Top edge coordinate relative to the viewport. |
| `right` | `f64` | Right edge coordinate relative to the viewport. |
| `bottom` | `f64` | Bottom edge coordinate relative to the viewport. |
| `left` | `f64` | Left edge coordinate relative to the viewport. |



<!-- @include: ../../../.fragments/modules/web/types/domrect.md -->
