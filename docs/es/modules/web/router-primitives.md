---
title: params y location
description: Lee parámetros de ruta y la ubicación actual de forma reactiva en tyrus:web.
---

# params y location

`params` y `location` dan acceso reactivo a los parámetros de la ruta coincidente y a la ruta, la query y el fragmento actuales.

<SignatureBlock label="Firma">params(): Record&lt;string, string&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` devuelve los segmentos capturados por la [`<Route>`](./route.md) coincidente como un `Record<string, string>`, indexado por el nombre del segmento. Indéxalo, `routeParams["id"]`, o usa los métodos de mapa `get`, `has`, `keys` y `size`; un segmento ausente se lee como ausente:

<!-- @include: ../../../.fragments/modules/web/router-primitives/params.md -->

Cada lectura consulta la ruta actual, por lo que una expresión que lee `routeParams` dentro de JSX o de un `effect` se actualiza automáticamente cuando cambia la URL.

## location

`location` devuelve un [`LocationInfo`](./types/locationinfo.md): `pathname` es la ruta actual, y `search()` y `hash()` devuelven la query y el fragmento. Importa `LocationInfo` por su nombre para leer estos miembros:

<!-- @include: ../../../.fragments/modules/web/router-primitives/location.md -->

Una lectura dentro de JSX o de un `effect` se suscribe a la navegación, por lo que los bindings anteriores se actualizan cuando cambia la ubicación.

## useParams y useLocation

`useParams` y `useLocation` son otros nombres para `params` y `location`, con las mismas firmas y el mismo comportamiento reactivo.
