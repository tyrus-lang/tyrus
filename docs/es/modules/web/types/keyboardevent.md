---
title: Tipo KeyboardEvent
description: Identidad de la tecla y métodos de control de los eventos de teclado.
---

# KeyboardEvent

Recibido por `onKeyDown`, `onKeyUp` y `onKeyPress`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `key` | `string` | El valor de la tecla, como `"Enter"` o `"a"`. |
| `code` | `string` | La tecla física, como `"KeyA"`, sea cual sea la distribución del teclado. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/keyboardevent.md -->
