---
title: Type TouchEvent
description: Number of active touch points.
---

# TouchEvent

Received by `onTouchStart`, `onTouchMove`, and `onTouchEnd`. For a gesture that also works with a mouse or a pen, use [`PointerEvent`](./pointerevent.md):

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `touchesCount` | `i32` | Number of fingers on the screen. |
| `preventDefault` | `() => void` | Cancels the default browser action. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/touchevent.md -->
