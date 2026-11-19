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

Cuando se omite `keyBy`, `<For>` usa la posición del elemento como clave. Indica `keyBy` para listas de objetos que puedan reordenarse o filtrarse. Las claves deben ser únicas y estar presentes en cada elemento; las claves no válidas o duplicadas se informan en la consola y se conserva la lista renderizada anterior. Los slots reutilizados se mueven con sus claves. Cuando una fila keyed conserva el mismo componente de función como raíz, reemplazar su elemento actualiza las propiedades, incluido `index`, y conserva su owner y sus señales locales. Los componentes de función anidados en la misma posición de recorrido y con la misma función también conservan sus owners y señales locales; cambiar la función o la posición descarta la instancia anterior. Las llamadas a `signal()` deben mantener el mismo orden en cada componente conservado. Los nodos HTML compatibles se reconcilian de forma recursiva; los nodos con refs, bindings o propiedades reactivas se reemplazan para que sus efectos sigan asociados a los nodos correctos. Cambiar la forma de la raíz descarta el ámbito anterior del elemento.



<!-- @include: ../../../../.fragments/modules/web/types/for.md -->
