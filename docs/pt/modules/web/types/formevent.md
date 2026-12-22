---
title: Tipo FormEvent
description: Alvo e métodos de controle dos eventos de formulário.
---

# FormEvent

Recebido por `onInput`, `onChange`, `onSubmit` e os demais handlers de formulário:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/formevent.md -->
