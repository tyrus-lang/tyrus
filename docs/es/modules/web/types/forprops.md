---
title: Tipo ForProps
description: Elementos y contenido alternativo de `<For>`.
---

# ForProps

Propiedades aceptadas por el componente de renderizado de listas reactivas `<For>`:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `each` | `unknown` | Una matriz o descriptor reactivo que devuelve una colección de elementos. |
| `fallback` | `unknown?` | Nodo o componente opcional renderizado cuando la colección está vacía. |
| `keyBy` | `string?` | Propiedad propia del elemento que contiene una clave única de texto o numérica finita. |

Cuando se omite `keyBy`, `<For>` usa la posición del elemento como clave. Indica `keyBy` para listas de objetos que puedan reordenarse o filtrarse. Las claves deben ser únicas y estar presentes en cada elemento; las claves no válidas o duplicadas se informan en la consola y se conserva la lista renderizada anterior. Los slots reutilizados se mueven con sus claves. Cuando la raíz de una fila keyed es el mismo componente de función y su lista de hijos no cambia, reordenar o reemplazar el elemento actualiza las propiedades, incluido `index`, y conserva el owner, las señales locales y los nodos DOM. Otras formas de raíz se vuelven a renderizar y se descarta el ámbito anterior; la reconciliación recursiva de VNodes para todas las formas sigue pendiente.



<!-- @include: ../../../../.fragments/modules/web/types/for.md -->
