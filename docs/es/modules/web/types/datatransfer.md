---
title: Tipo DataTransfer
description: Datos que transporta una operación de arrastre.
---

# DataTransfer

Datos que transporta una operación de arrastre, leídos de `dataTransfer` en [`DragEvent`](./dragevent.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `dropEffect` | `string` | El efecto de soltado que ve el usuario: `"none"`, `"copy"`, `"link"` o `"move"`. Asignable. |
| `effectAllowed` | `string` | Los efectos que permite el origen del arrastre, como `"move"` o `"copyMove"`. Asignable en `onDragStart`. |
| `types` | `string[]` | Los formatos definidos en el arrastre, como `"text/plain"`. |
| `files` | [`WebFile[]`](./webfile.md) | Los archivos que se sueltan, en `onDrop`. |
| `setDragImage` | `(element: EventTarget, x: i32, y: i32) => void` | Dibuja `element` bajo el puntero, sujeto por ese punto; llámalo en `onDragStart`. |
| `getData` | `(format: string) => string` | El dato almacenado para `format`, o una cadena vacía. |
| `setData` | `(format: string, data: string) => void` | Almacena `data` para `format`; llámalo en `onDragStart`. |
| `clearData` | `() => void` | Elimina todos los formatos almacenados. |

<!-- @include: ../../../../.fragments/modules/web/types/datatransfer.md -->
