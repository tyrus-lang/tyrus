---
title: Type DragEvent
description: Drag pointer coordinates, transferred data, and control methods.
---

# DragEvent

Drag event data received by `onDragStart`, `onDragOver`, `onDrop`, and the other drag handlers:

| Field | Type | Description |
|-------|------|-------------|
| `target` | `EventTarget` | The element the event was dispatched to. |
| `clientX` | `i32` | Horizontal pointer coordinate in the viewport. |
| `clientY` | `i32` | Vertical pointer coordinate in the viewport. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | The data being dragged and the allowed drop effects. |
| `preventDefault` | `() => void` | Cancels the default browser action; call it in `onDragOver` to allow a drop. |
| `stopPropagation` | `() => void` | Prevents bubbling of the event up the DOM tree. |



<!-- @include: ../../../.fragments/modules/web/types/dragevent.md -->

Read `dataTransfer` into a `let` binding to change `dropEffect` or `effectAllowed`, because fields of an event parameter cannot be assigned:

<!-- @include: ../../../.fragments/modules/web/types/dragevent-drop-target.md -->
