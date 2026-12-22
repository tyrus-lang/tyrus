---
title: Tipo PointerEvent
description: Um evento de mouse que também diz de qual ponteiro veio.
---

# PointerEvent

Recebido por `onPointerDown`, `onPointerMove`, `onPointerUp`, `onPointerCancel` e os demais handlers de ponteiro. O mouse, a caneta e cada dedo são um ponteiro próprio:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `target` | [`EventTarget`](./eventtarget.md) | O elemento para o qual o evento foi disparado. |
| `currentTarget` | [`EventTarget`](./eventtarget.md) | O elemento cujo handler está executando. |
| `clientX` | `i32` | Coordenada horizontal na área visível. |
| `clientY` | `i32` | Coordenada vertical na área visível. |
| `button` | `i32` | O botão que mudou: `0` principal, `1` do meio, `2` secundário e `-1` quando nenhum mudou. |
| `relatedTarget` | [`EventTarget?`](./eventtarget.md) | O outro elemento de um movimento entre elementos: aquele em que se entrou em `onMouseLeave`, aquele de que se saiu em `onMouseEnter`. Ausente na borda da página. |
| `pointerId` | `i32` | Identifica o ponteiro do momento em que desce até subir. |
| `pointerType` | `string` | `"mouse"`, `"pen"` ou `"touch"`. |
| `isPrimary` | `boolean` | `false` para o segundo dedo de um gesto e os seguintes. |
| `pressure` | `f64` | De `0.0` a `1.0`; `0.5` para um botão pressionado que não a mede. |
| `preventDefault` | `() => void` | Cancela a ação padrão do navegador. |
| `stopPropagation` | `() => void` | Impede que o evento chegue aos elementos acima. |

<!-- @include: ../../../../.fragments/modules/web/types/pointerevent.md -->
