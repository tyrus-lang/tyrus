---
title: Tipo PointerEvent
description: Un evento del ratón que también dice de qué puntero proviene.
---

# PointerEvent

Recibido por `onPointerDown`, `onPointerMove`, `onPointerUp`, `onPointerCancel` y los demás manejadores de puntero. El ratón, el lápiz y cada dedo son un puntero propio:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `clientX` | `i32` | Coordenada horizontal en el área visible. |
| `clientY` | `i32` | Coordenada vertical en el área visible. |
| `button` | `i32` | El botón que cambió: `0` principal, `1` central, `2` secundario y `-1` cuando ninguno cambió. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | El otro elemento de un movimiento entre elementos: aquel en que se entró en `onMouseLeave`, aquel del que se salió en `onMouseEnter`. Ausente en el borde de la página. |
| `pointerId` | `i32` | Identifica el puntero desde que baja hasta que sube. |
| `pointerType` | `string` | `"mouse"`, `"pen"` o `"touch"`. |
| `isPrimary` | `boolean` | `false` para el segundo dedo de un gesto y los siguientes. |
| `pressure` | `f64` | De `0.0` a `1.0`; `0.5` para un botón presionado que no la mide. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/pointerevent.md -->
