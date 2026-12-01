---
title: Tipo MouseEvent
description: Coordenadas e métodos de controle dos eventos de mouse.
---

# MouseEvent

Evento de mouse sintético repassado aos manipuladores `onClick`, `onMouseDown` e outros manipuladores de clique:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu o evento de mouse. |
| `clientX` | `i32` | Coordenada horizontal dentro da viewport do cliente. |
| `clientY` | `i32` | Coordenada vertical dentro da viewport do cliente. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/mouseevent.md -->
