---
title: Type VirtualWindow
description: Visible item range and layout offsets for virtualization.
---

# VirtualWindow

Represents calculated virtualization slice metrics returned by `calculateVirtualWindow`:

| Field | Type | Description |
|-------|------|-------------|
| `startIndex` | `i32` | Zero-based index of the first item to render in the virtual window. |
| `endIndex` | `i32` | Exclusive upper bound index of items to render in the virtual window. |
| `offsetY` | `i32` | Vertical top translation offset in pixels for spacer positioning. |
| `totalHeight` | `i32` | Total height in pixels, saturated at `i32::MAX`. |



<!-- @include: ../../../.fragments/modules/web/types/virtualwindow.md -->
