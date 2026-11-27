---
title: Tipo RouteProps
description: Padrão de caminho, visualização renderizada e parâmetros da rota.
---

# RouteProps

Propriedades passadas para [`Route`](../route.md) e recebidas pelos componentes de página:

| Campo | Tipo | Descrição |
|-------|------|-----------|
| `path` | `string` | O padrão de URL a ser correspondido. |
| `component` | `unknown?` | Função componente opcional a ser renderizada. |
| `element` | `unknown?` | Elemento JSX opcional a ser renderizado. |
| `params` | `unknown?` | Parâmetros dinâmicos extraídos da URL. |



<!-- @include: ../../../../.fragments/modules/web/types/routeprops.md -->
