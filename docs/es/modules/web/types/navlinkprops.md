---
title: Tipo NavLinkProps
description: Destino y clase activa de `NavLink`.
---

# NavLinkProps

Propiedades aceptadas por [`NavLink`](../link.md):

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `to` | `string` | Ruta de destino de la navegación. |
| `class` | `string?` | Nombre de clase CSS base. |
| `className` | `string?` | Alias de `class`. |
| `activeClass` | `string?` | Clase CSS aplicada al estar activo (por defecto: `"active"`). |
| `exact` | `bool?` | Exige una coincidencia exacta de la ruta. |
| `target` | `string?` | Destino nativo del ancla. |
| `rel` | `string?` | Atributo nativo de relación. |
| `download` | `(string | bool)?` | Atributo nativo de descarga. |
| `id` | `string?` | Identificador nativo del ancla. |
| `title` | `string?` | Título nativo del ancla. |
| `aria-label` | `string?` | Nombre accesible del ancla. |
| `aria-current` | `string?` | Valor del estado activo; por defecto: `"page"`. |
| `onClick` | `unknown?` | Manejador opcional de evento de clic. |
| `prefetch` | `bool?` | Precarga una ruta diferida coincidente al pasar el puntero o al recibir foco del teclado cuando es `true`. |



<!-- @include: ../../../../.fragments/modules/web/types/navlinkprops.md -->
