---
title: Type DataTransfer
description: Data carried by a drag operation.
---

# DataTransfer

Data carried by a drag operation, read from [`DragEvent`](./dragevent.md) `dataTransfer`:

| Field | Type | Description |
|-------|------|-------------|
| `dropEffect` | `string` | The drop effect shown to the user: `"none"`, `"copy"`, `"link"`, or `"move"`. Assignable. |
| `effectAllowed` | `string` | The effects the drag source allows, such as `"move"` or `"copyMove"`. Assignable in `onDragStart`. |
| `types` | `string[]` | The formats set on the drag, such as `"text/plain"`. |
| `files` | [`WebFile[]`](./webfile.md) | The files being dropped, in `onDrop`. |
| `setDragImage` | `(element: EventTarget, x: i32, y: i32) => void` | Draws `element` under the pointer, held at that point; call it in `onDragStart`. |
| `getData` | `(format: string) => string` | The data stored for `format`, or an empty string. |
| `setData` | `(format: string, data: string) => void` | Stores `data` for `format`; call it in `onDragStart`. |
| `clearData` | `() => void` | Removes every stored format. |

<!-- @include: ../../../.fragments/modules/web/types/datatransfer.md -->
