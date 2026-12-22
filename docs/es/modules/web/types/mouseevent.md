---
title: Tipo MouseEvent
description: Coordenadas, botón y métodos de control de los eventos del ratón.
---

# MouseEvent

Recibido por `onClick`, `onMouseDown`, `onMouseEnter`, `onMouseLeave` y los demás manejadores del ratón:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `clientX` | `i32` | Coordenada horizontal en el área visible. |
| `clientY` | `i32` | Coordenada vertical en el área visible. |
| `button` | `i32` | El botón que cambió: `0` principal, `1` central, `2` secundario y `-1` cuando ninguno cambió. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | El otro elemento de un movimiento entre elementos: aquel en que se entró en `onMouseLeave`, aquel del que se salió en `onMouseEnter`. Ausente en el borde de la página. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/mouseevent.md -->
