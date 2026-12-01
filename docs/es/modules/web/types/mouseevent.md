---
title: Tipo MouseEvent
description: Coordenadas y métodos de control de eventos del ratón.
---

# MouseEvent

Evento sintético de mouse entregado a los manejadores `onClick`, `onMouseDown` y otros eventos del ratón:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM que recibió el evento del ratón. |
| `clientX` | `i32` | Coordenada horizontal dentro de la ventana gráfica del cliente. |
| `clientY` | `i32` | Coordenada vertical dentro de la ventana gráfica del cliente. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/mouseevent.md -->
