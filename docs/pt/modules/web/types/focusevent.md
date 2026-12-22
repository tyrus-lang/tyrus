---
title: Tipo FocusEvent
description: Se o alvo tem foco, e de onde o foco veio ou para onde foi.
---

# FocusEvent

Recebido por `onFocus`, `onBlur`, `onFocusIn` e `onFocusOut`:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `isFocused` | `boolean` | Se o alvo tem o foco quando o handler executa. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | O elemento que perde o foco, ou o que o recebe em `onBlur`. Ausente quando o foco sai da página. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/focusevent.md -->
