---
title: Tipo TouchEvent
description: Número de pontos de toque ativos.
---

# TouchEvent

Recebido por `onTouchStart`, `onTouchMove` e `onTouchEnd`. Para um gesto que também funcione com mouse ou caneta, use [`PointerEvent`](./pointerevent.md):

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `touchesCount` | `i32` | Número de dedos na tela. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/touchevent.md -->
