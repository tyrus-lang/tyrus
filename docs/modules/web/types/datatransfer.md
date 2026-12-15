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
| `getData` | `(format: string) => string` | The data stored for `format`, or an empty string. |
| `setData` | `(format: string, data: string) => void` | Stores `data` for `format`; call it in `onDragStart`. |
| `clearData` | `() => void` | Removes every stored format. |

<!-- @include: ../../../.fragments/modules/web/types/datatransfer.md -->
