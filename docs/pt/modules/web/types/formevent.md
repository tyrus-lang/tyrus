---
title: Tipo FormEvent
description: Alvo e métodos de controle dos eventos de formulário.
---

# FormEvent

Evento sintético de formulário repassado aos manipuladores `onInput`, `onChange` e outros eventos de DOM:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `target` | `EventTarget` | O elemento do DOM que recebeu a interação do usuário. |
| `preventDefault` | `(() => void)?` | Cancela o comportamento padrão do navegador quando invocado. |
| `stopPropagation` | `(() => void)?` | Impede a propagação do evento na árvore DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/formevent.md -->
