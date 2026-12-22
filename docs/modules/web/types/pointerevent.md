---
title: Type PointerEvent
description: A mouse event that also says which pointer it came from.
---

# PointerEvent

Received by `onPointerDown`, `onPointerMove`, `onPointerUp`, `onPointerCancel`, and the other pointer handlers. A mouse, a pen, and each finger are a pointer of their own:

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `clientX` | `i32` | Horizontal coordinate in the viewport. |
| `clientY` | `i32` | Vertical coordinate in the viewport. |
| `button` | `i32` | The button that changed: `0` main, `1` middle, `2` secondary, and `-1` when none did. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | The other element of a move between elements: the one entered in `onMouseLeave`, the one left in `onMouseEnter`. Absent at the edge of the page. |
| `pointerId` | `i32` | Identifies the pointer from the moment it goes down until it goes up. |
| `pointerType` | `string` | `"mouse"`, `"pen"`, or `"touch"`. |
| `isPrimary` | `boolean` | `false` for the second finger of a gesture and the ones after it. |
| `pressure` | `f64` | From `0.0` to `1.0`; `0.5` for a pressed button that does not measure it. |
| `preventDefault` | `() => void` | Cancels the default browser action. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/pointerevent.md -->
