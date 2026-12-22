---
title: Tipo DataTransfer
description: Dados transportados por uma operação de arraste.
---

# DataTransfer

Dados transportados por uma operação de arraste, lidos de `dataTransfer` em [`DragEvent`](./dragevent.md):

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `dropEffect` | `string` | O efeito de soltura exibido ao usuário: `"none"`, `"copy"`, `"link"` ou `"move"`. Atribuível. |
| `effectAllowed` | `string` | Os efeitos que a origem do arraste permite, como `"move"` ou `"copyMove"`. Atribuível em `onDragStart`. |
| `types` | `string[]` | Os formatos definidos no arraste, como `"text/plain"`. |
| `files` | [`WebFile[]`](./webfile.md) | Os arquivos soltos, em `onDrop`. |
| `setDragImage` | `(element: EventTarget, x: i32, y: i32) => void` | Desenha `element` sob o ponteiro, preso por esse ponto; chame-o em `onDragStart`. |
| `getData` | `(format: string) => string` | O dado armazenado para `format`, ou uma string vazia. |
| `setData` | `(format: string, data: string) => void` | Armazena `data` para `format`; chame-o em `onDragStart`. |
| `clearData` | `() => void` | Remove todos os formatos armazenados. |

<!-- @include: ../../../../.fragments/modules/web/types/datatransfer.md -->
