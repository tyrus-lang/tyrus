---
title: Tipo DragEvent
description: Coordenadas do ponteiro, dados transferidos e métodos de controle do arraste.
---

# DragEvent

Dados de arraste recebidos por `onDragStart`, `onDragOver`, `onDrop` e os demais handlers de arraste:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | `EventTarget` | O elemento para o qual o evento foi disparado. |
| `clientX` | `i32` | Coordenada horizontal do ponteiro na área visível. |
| `clientY` | `i32` | Coordenada vertical do ponteiro na área visível. |
| `dataTransfer` | [`DataTransfer`](./datatransfer.md) | Os dados arrastados e os efeitos de soltura permitidos. |
| `preventDefault` | `() => void` | Cancela o comportamento padrão do navegador; chame-o em `onDragOver` para permitir a soltura. |
| `stopPropagation` | `() => void` | Impede a propagação do evento na árvore DOM. |



<!-- @include: ../../../../.fragments/modules/web/types/dragevent.md -->

Leia `dataTransfer` para uma binding `let` para alterar `dropEffect` ou `effectAllowed`, pois os campos de um parâmetro de evento não podem ser atribuídos:

<!-- @include: ../../../../.fragments/modules/web/types/dragevent-drop-target.md -->
