---
title: Tipo KeyboardEvent
description: Identificação da tecla e métodos de controle dos eventos de teclado.
---

# KeyboardEvent

Evento de teclado sintético repassado aos manipuladores `onKeyDown`, `onKeyUp` e `onKeyPress`:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM em foco durante a digitação. |
| `key` | `string` | Valor textual da tecla pressionada (ex: `"Enter"`, `"Escape"`). |
| `code` | `string` | Código físico do identificador da tecla. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |




<!-- @include: ../../../../.fragments/modules/web/types/keyboardevent.md -->
