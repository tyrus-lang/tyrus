---
title: Tipo FormEvent
description: Destino y métodos de control de eventos de formulario.
---

# FormEvent

Evento sintético de formulario entregado a los manejadores `onInput`, `onChange` y otros eventos del DOM:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `target` | `EventTarget` | El elemento del DOM que recibió la interacción del usuario. |
| `preventDefault` | `(() => void)?` | Cancela la acción predeterminada del navegador cuando se invoca. |
| `stopPropagation` | `(() => void)?` | Impide la propagación del evento en el árbol del DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/formevent.md -->
