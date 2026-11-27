---
title: Tipo LinkProps
description: Destino y comportamiento de clic de `Link`.
---

# LinkProps

Propiedades aceptadas por [`Link`](../link.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `to` | `string` | Ruta de destino de la navegación. |
| `class` | `string?` | Nombre opcional de clase CSS. |
| `className` | `string?` | Alias de `class`. |
| `target` | `string?` | Destino nativo del ancla. |
| `rel` | `string?` | Atributo nativo de relación. |
| `download` | `(string | bool)?` | Atributo nativo de descarga. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `onClick` | `unknown?` | Manejador opcional de evento de clic. |
| `prefetch` | `bool?` | Precarga una ruta diferida coincidente al pasar el puntero o al recibir foco del teclado cuando es `true`. |



<!-- @include: ../../../../.fragments/modules/web/types/linkprops.md -->
