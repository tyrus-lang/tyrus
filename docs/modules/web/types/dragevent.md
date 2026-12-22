---
title: Type DragEvent
description: Drag pointer coordinates, transferred data, and control methods.
---

# DragEvent

Received by `onDragStart`, `onDragOver`, `onDragLeave`, `onDrop`, and the other drag handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | The element the event was dispatched to. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | The element whose handler is running. |
| `clientX` | `i32` | Horizontal coordinate in the viewport. |
| `clientY` | `i32` | Vertical coordinate in the viewport. |
| `button` | `i32` | The button that changed: `0` main, `1` middle, `2` secondary, and `-1` when none did. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | The other element of a move between elements: the one entered in `onMouseLeave`, the one left in `onMouseEnter`. Absent at the edge of the page. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | The data being dragged and the allowed drop effects. |
| `preventDefault` | `() => void` | Cancels the default browser action; call it in `onDragOver` to allow a drop. |
| `stopPropagation` | `() => void` | Keeps the event from reaching the elements above. |

<!-- @include: ../../../.fragments/modules/web/types/dragevent.md -->

Read `dataTransfer` into a `let` binding to change `dropEffect` or `effectAllowed`, because fields of an event parameter cannot be assigned:

<!-- @include: ../../../.fragments/modules/web/types/dragevent-drop-target.md -->
