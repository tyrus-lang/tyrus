---
title: Tipo DragEvent
description: Coordenadas del puntero, datos transferidos y métodos de control del arrastre.
---

# DragEvent

Datos de arrastre que reciben `onDragStart`, `onDragOver`, `onDrop` y los demás handlers de arrastre:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento al que se despachó el evento. |
| `clientX` | `i32` | Coordenada horizontal del puntero en el área visible. |
| `clientY` | `i32` | Coordenada vertical del puntero en el área visible. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | Los datos arrastrados y los efectos de soltado permitidos. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador; llámalo en `onDragOver` para permitir el soltado. |
| `stopPropagation` | `() => void` | Impide la propagación del evento en el árbol del DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/dragevent.md -->

Lee `dataTransfer` en un binding `let` para cambiar `dropEffect` o `effectAllowed`, porque los campos de un parámetro de evento no se pueden asignar:

<!-- @include: ../../../../.fragments/modules/web/types/dragevent-drop-target.md -->
