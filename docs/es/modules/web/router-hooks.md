---
title: useParams y useLocation
description: Acceda a parámetros dinámicos de ruta y ubicación del navegador en tyrus:web.
---

# useParams y useLocation

`useParams` y `useLocation` proporcionan acceso reactivo a los parámetros de URL, ruta activa, consultas de búsqueda y fragmentos hash.

<SignatureBlock label="Firma">useParams(): Signal&lt;any&gt;
useLocation(): LocationInfo</SignatureBlock>

## useParams

`useParams` devuelve una señal reactiva que contiene los parámetros dinámicos capturados por la [`<Route>`](./route.md) activa:

```tyrus
import { useParams } from "tyrus:web";

export const ItemDetail = () => {
    const params = useParams();

    return (
        <div>
            <h2>Item ID: {params().id}</h2>
        </div>
    );
};
```

Siempre que el parámetro en la URL cambie, cualquier expresión que lea `params()` se actualiza automáticamente.

## useLocation

`useLocation` proporciona descriptores de acceso reactivos para inspeccionar la URL activa:

```tyrus
import { useLocation } from "tyrus:web";

export const Breadcrumbs = () => {
    const loc = useLocation();

    return (
        <div class="breadcrumbs">
            <span>Path: {loc.pathname}</span>
            <span>Search: {loc.search()}</span>
            <span>Hash: {loc.hash()}</span>
        </div>
    );
};
```
