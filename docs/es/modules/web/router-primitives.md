---
title: params y location
description: Acceso reactivo a parametros dinamicos de ruta y ubicacion del navegador mediante signals en tyrus:web.
---

# params y location

`params` y `location` proporcionan acceso reactivo a los parametros de URL, ruta activa, consultas de busqueda y fragmentos hash mediante signals puros.

<SignatureBlock label="Firma">params(): Signal&lt;any&gt;
location(): LocationInfo</SignatureBlock>

## params

`params` devuelve una senal reactiva que contiene los parametros dinamicos capturados por la [`<Route>`](./route.md) activa:

```tyrus
import { params } from "tyrus:web";

export const ItemDetail = () => {
    const routeParams = params();

    return (
        <div>
            <h2>Item ID: {routeParams().id}</h2>
        </div>
    );
};
```

Siempre que el parametro de la URL cambie, cualquier expresion que lea `routeParams()` se actualiza automaticamente.

## location

`location` proporciona descriptores de acceso reactivos para inspeccionar la URL activa:

```tyrus
import { location } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = location();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
