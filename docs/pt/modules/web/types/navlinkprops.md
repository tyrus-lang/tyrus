---
title: Tipo NavLinkProps
description: Destino e classe ativa de `NavLink`.
---

# NavLinkProps

Propriedades aceitas por [`NavLink`](../link.md):

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `to` | `string` | Caminho de destino da rota. |
| `class` | `string?` | Nome de classe CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Classe CSS aplicada quando ativo (padrão: `"active"`). |
| `exact` | `bool?` | Exige correspondência exata da rota. |
| `target` | `string?` | Destino nativo da âncora. |
| `rel` | `string?` | Atributo nativo de relação. |
| `download` | `(string | bool)?` | Atributo nativo de download. |
| `id` | `string?` | Identificador nativo da âncora. |
| `title` | `string?` | Título nativo da âncora. |
| `aria-label` | `string?` | Nome acessível da âncora. |
| `aria-current` | `string?` | Valor do estado ativo; padrão: `"page"`. |
| `onClick` | `unknown?` | Manipulador opcional de evento de clique. |
| `prefetch` | `bool?` | Pré-carrega uma rota sob demanda correspondente ao passar o ponteiro ou ao receber foco do teclado quando `true`. |



<!-- @include: ../../../../.fragments/modules/web/types/navlinkprops.md -->
