---
title: Tipo VirtualForProps
description: Ventana de altura fija, clave estable y opciones del contenedor de `<VirtualFor>`.
---

# VirtualForProps

Propiedades aceptadas por el componente de virtualización de listas con altura fija `<VirtualFor>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `each` | `unknown` | Un array o accessor reactivo que devuelve la colección. |
| `itemHeight` | `i32` | Altura fija y positiva de la fila en píxeles. |
| `height` | `i32` | Altura positiva del área de desplazamiento en píxeles. |
| `keyBy` | `string` | Propiedad propia del elemento con clave única de cadena o número finito. |
| `overscan` | `i32?` | Entero de 0 a 1000; filas adicionales renderizadas antes y después del área visible, valor predeterminado 3. |
| `fallback` | `unknown?` | Contenido opcional para una colección vacía. |
| `className` | `string?` | Clase aplicada al contenedor de desplazamiento. |
| `aria-label` | `string?` | Etiqueta accesible aplicada al contenedor de desplazamiento. |

El callback de renderizado recibe `(item, originalIndex)`. Las filas deben conservar la altura declarada; este componente no mide filas de altura variable.



<!-- @include: ../../../../.fragments/modules/web/types/virtualforprops.md -->
