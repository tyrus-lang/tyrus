---
title: Tipo KeyboardEvent
description: Identidade da tecla e métodos de controle dos eventos de teclado.
---

# KeyboardEvent

Recebido por `onKeyDown`, `onKeyUp` e `onKeyPress`:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `key` | `string` | O valor da tecla, como `"Enter"` ou `"a"`. |
| `code` | `string` | A tecla física, como `"KeyA"`, qualquer que seja o layout do teclado. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/keyboardevent.md -->
