---
title: Tipo KeyboardEvent
description: Identidad de tecla y métodos de control de eventos de teclado.
---

# KeyboardEvent

Evento sintético de teclado entregado a los manejadores `onKeyDown`, `onKeyUp` y `onKeyPress`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM con foco durante la pulsación. |
| `key` | `string` | Valor de la tecla pulsada (ej: `"Enter"`, `"Escape"`). |
| `code` | `string` | Identificador físico del código de la tecla. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |




<!-- @include: ../../../../.fragments/modules/web/types/keyboardevent.md -->
