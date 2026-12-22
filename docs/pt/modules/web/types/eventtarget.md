---
title: Tipo EventTarget
description: Um elemento da página, como os eventos e `queryElement` o entregam.
---

# EventTarget

Um elemento da página. Todo evento carrega dois deles, e [`queryElement`](../dom.md) encontra um pelo seletor:

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `id` | `string` | O atributo `id`, ou uma string vazia. |
| `value` | `string` | Texto atual de um controle de formulário. |
| `checked` | `boolean?` | Estado de um checkbox ou radio button. |
| `name` | `string?` | O atributo `name` de um controle de formulário. |
| `files` | [`WebFile[]?`](./webfile.md) | Os arquivos escolhidos num `<input type="file">`. |
| `scrollTop`, `scrollLeft` | `f64` | Quanto o conteúdo está rolado. Podem ser atribuídos. |
| `scrollHeight`, `scrollWidth` | `f64` | Tamanho do conteúdo inteiro, inclusive o que está fora da vista. |
| `clientHeight`, `clientWidth` | `f64` | Tamanho da parte visível, sem bordas nem barras de rolagem. |
| `scrollBy` | `(x: f64, y: f64) => void` | Rola o conteúdo por uma distância. |
| `scrollTo` | `(x: f64, y: f64) => void` | Rola o conteúdo até uma posição. |
| `contains` | `(other: EventTarget?) => boolean` | Se `other` é este elemento ou está dentro dele; `false` quando `other` está ausente. |
| `closest` | `(selector: string) => EventTarget?` | O elemento mais próximo que corresponde, a partir deste e subindo. |
| `setPointerCapture` | `(pointerId: i32) => void` | Envia todos os eventos desse ponteiro para este elemento até ele ser liberado. |
| `releasePointerCapture` | `(pointerId: i32) => void` | Encerra a captura. |
| `hasPointerCapture` | `(pointerId: i32) => boolean` | Se este elemento está capturando esse ponteiro. |

<!-- @include: ../../../../.fragments/modules/web/types/eventtarget.md -->
