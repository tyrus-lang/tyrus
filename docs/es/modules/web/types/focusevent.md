---
title: Tipo FocusEvent
description: Si el destino tiene el foco, y de dónde vino o adónde fue.
---

# FocusEvent

Recibido por `onFocus`, `onBlur`, `onFocusIn` y `onFocusOut`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | El elemento al que se despachó el evento. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | El elemento cuyo manejador se está ejecutando. |
| `isFocused` | `boolean` | Si el destino tiene el foco cuando se ejecuta el manejador. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | El elemento que pierde el foco, o el que lo recibe en `onBlur`. Ausente cuando el foco sale de la página. |
| `preventDefault` | `() => void` | Cancela la acción predeterminada del navegador. |
| `stopPropagation` | `() => void` | Evita que el evento llegue a los elementos superiores. |

<!-- @include: ../../../../.fragments/modules/web/types/focusevent.md -->
