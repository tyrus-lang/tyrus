---
title: Tipo DragEvent
description: Coordenadas del puntero, datos transferidos y métodos de control del arrastre.
---

# DragEvent

Recibido por `onDragStart`, `onDragOver`, `onDragLeave`, `onDrop` y los demás manejadores de arrastre:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `clientX` | `i32` | Coordenada horizontal en el área visible. |
| `clientY` | `i32` | Coordenada vertical en el área visible. |
| `button` | `i32` | El botón que cambió: `0` principal, `1` central, `2` secundario y `-1` cuando ninguno cambió. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | El otro elemento de un movimiento entre elementos: aquel en que se entró en `onMouseLeave`, aquel del que se salió en `onMouseEnter`. Ausente en el borde de la página. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | Los datos arrastrados y los efectos de soltado permitidos. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador; llámalo en `onDragOver` para permitir soltar. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/dragevent.md -->

Lee `dataTransfer` en un binding `let` para cambiar `dropEffect` o `effectAllowed`, porque los campos de un parámetro de evento no se pueden asignar:

<!-- @include: ../../../../.fragments/modules/web/types/dragevent-drop-target.md -->
