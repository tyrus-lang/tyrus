---
title: Tipo LocationInfo
description: Ruta, query y fragmento actuales devueltos por `location`.
---

# LocationInfo

Vista reactiva de la URL actual devuelta por [`location`](../router-primitives.md#location). Leer un miembro dentro de JSX o de un `effect` suscribe la lectura a la navegación:

| Campo | Tipo | Descripción |
|-------|------|-------------|
| `pathname` | `string` | La ruta actual, sin la base del router. |
| `search` | `() => string` | La query string, incluido `?`, o una cadena vacía. |
| `hash` | `() => string` | El fragmento, incluido `#`, o una cadena vacía. |

Importa `LocationInfo` por su nombre para leer sus miembros, como cualquier interfaz de un módulo `tyrus:*`.

<!-- @include: ../../../../.fragments/modules/web/router-primitives/location.md -->
