---
title: Tipo DragEvent
description: Coordenadas do ponteiro, dados transferidos e métodos de controle do arraste.
---

# DragEvent

Recebido por `onDragStart`, `onDragOver`, `onDragLeave`, `onDrop` e os demais handlers de arraste:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `clientX` | `i32` | Coordenada horizontal na área visível. |
| `clientY` | `i32` | Coordenada vertical na área visível. |
| `button` | `i32` | O botão que mudou: `0` principal, `1` do meio, `2` secundário e `-1` quando nenhum mudou. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | O outro elemento de um movimento entre elementos: aquele em que se entrou em `onMouseLeave`, aquele de que se saiu em `onMouseEnter`. Ausente na borda da página. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | Os dados arrastados e os efeitos de soltura permitidos. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador; chame-o em `onDragOver` para permitir a soltura. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/dragevent.md -->

Leia `dataTransfer` para uma binding `let` para alterar `dropEffect` ou `effectAllowed`, pois os campos de um parâmetro de evento não podem ser atribuídos:

<!-- @include: ../../../../.fragments/modules/web/types/dragevent-drop-target.md -->
