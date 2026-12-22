---
title: Tipo MouseEvent
description: Coordenadas, botão e métodos de controle dos eventos de mouse.
---

# MouseEvent

Recebido por `onClick`, `onMouseDown`, `onMouseEnter`, `onMouseLeave` e os demais handlers de mouse:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `clientX` | `i32` | Coordenada horizontal na área visível. |
| `clientY` | `i32` | Coordenada vertical na área visível. |
| `button` | `i32` | O botão que mudou: `0` principal, `1` do meio, `2` secundário e `-1` quando nenhum mudou. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | O outro elemento de um movimento entre elementos: aquele em que se entrou em `onMouseLeave`, aquele de que se saiu em `onMouseEnter`. Ausente na borda da página. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/mouseevent.md -->
