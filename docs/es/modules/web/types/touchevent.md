---
title: Tipo TouchEvent
description: Número de puntos de contacto activos.
---

# TouchEvent

Recibido por `onTouchStart`, `onTouchMove` y `onTouchEnd`. Para un gesto que también funcione con ratón o lápiz, usa [`PointerEvent`](./pointerevent.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `touchesCount` | `i32` | Número de dedos en la pantalla. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/touchevent.md -->
