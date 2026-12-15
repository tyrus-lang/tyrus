---
title: Tipo RouteProps
description: Patrón de ruta, vista renderizada y parámetros de ruta.
---

# RouteProps

Propiedades que se pasan a [`Route`](../route.md) y se reciben en los componentes de página:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `path` | `string` | El patrón de URL a coincidir. |
| `component` | `unknown?` | Función componente opcional a renderizar. |
| `element` | `unknown?` | Elemento JSX opcional a renderizar. |
| `params` | `Record<string, string>?` | Parámetros dinámicos extraídos de la URL, indexados por el nombre del segmento. |



<!-- @include: ../../../../.fragments/modules/web/types/routeprops.md -->
