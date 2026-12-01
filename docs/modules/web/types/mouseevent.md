---
title: Type MouseEvent
description: Pointer coordinates and control methods for mouse events.
---

# MouseEvent

Synthetic mouse event passed to `onClick`, `onMouseDown`, and other mouse handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The DOM element receiving the mouse event. |
| `clientX` | `i32` | Horizontal coordinate within the client viewport. |
| `clientY` | `i32` | Vertical coordinate within the client viewport. |
| `preventDefault` | `(() => void)?` | Cancels default browser action when provided. |
| `stopPropagation` | `(() => void)?` | Prevents bubbling of the event up the DOM tree. |



<!-- @include: ../../../.fragments/modules/web/types/mouseevent.md -->
