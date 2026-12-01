---
title: Tipo LinkProps
description: Destino e comportamento de clique de `Link`.
---

# LinkProps

Propriedades aceitas por [`Link`](../link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome opcional de classe CSS. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo da âncora. |
| `rel` | `string?` | Atributo nativo de relação. |
| `download` | `(string | bool)?` | Atributo nativo de download. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |
| `prefetch` | `bool?` | Pré-carrega uma rota sob demanda correspondente ao passar o ponteiro ou ao receber foco do teclado quando `true`. |



<!-- @include: ../../../../.fragments/modules/web/types/linkprops.md -->
