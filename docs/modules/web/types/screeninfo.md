---
title: Type ScreenInfo
description: Display dimensions and color depth.
---

# ScreenInfo

Represents display physical dimensions and pixel metrics returned by `getScreenInfo`:

| Field | Type | Description |
|-------|------|-------------|
| `width` | `i32` | Total screen display width in pixels. |
| `height` | `i32` | Total screen display height in pixels. |
| `availWidth` | `i32` | Available screen width excluding system taskbars in pixels. |
| `availHeight` | `i32` | Available screen height excluding system taskbars in pixels. |
| `colorDepth` | `i32` | Bit depth of the color palette of the screen. |



<!-- @include: ../../../.fragments/modules/web/types/screeninfo.md -->
