---
title: Tipo FormEvent
description: Destino y métodos de control de los eventos de formulario.
---

# FormEvent

Recibido por `onInput`, `onChange`, `onSubmit` y los demás manejadores de formulario:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/formevent.md -->
