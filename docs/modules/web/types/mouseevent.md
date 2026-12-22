---
title: Type MouseEvent
description: Pointer coordinates, button, and control methods for mouse events.
---

# MouseEvent

Received by `onClick`, `onMouseDown`, `onMouseEnter`, `onMouseLeave`, and the other mouse handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `clientX` | `i32` | Horizontal coordinate in the viewport. |
| `clientY` | `i32` | Vertical coordinate in the viewport. |
| `button` | `i32` | The button that changed: `0` main, `1` middle, `2` secondary, and `-1` when none did. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | The other element of a move between elements: the one entered in `onMouseLeave`, the one left in `onMouseEnter`. Absent at the edge of the page. |
| `preventDefault` | `() => void` | Cancels the default browser action. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/mouseevent.md -->
