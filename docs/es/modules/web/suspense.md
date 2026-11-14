---
title: Suspense
description: Coordina recursos asíncronos y muestra una interfaz de fallback durante la carga en tyrus:web.
---

# Suspense

`<Suspense>` coordina recursos asíncronos creados por `resource()` en componentes hijos, mostrando una interfaz de fallback hasta que se resuelvan todas las operaciones asíncronas pendientes.

<SignatureBlock label="Firma">&lt;Suspense fallback={fallbackNode}&gt;{children}&lt;/Suspense&gt;</SignatureBlock>

## Uso

Envuelve subárboles asíncronos dentro de `<Suspense>` y proporciona un elemento `fallback` para mostrar mientras se cargan los datos:

```tyrus
import { Suspense, resource, fetchJson, VNode } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

export const UserCard = (): VNode => {
    const [user] = resource((): Promise<UserProfileData> => {
        return fetchJson<UserProfileData>("/api/user");
    });

    return (
        <Suspense fallback={<p class="loading">Loading user profile...</p>}>
            <div class="user-card">
                <h3>{user.name}</h3>
                <p>{user.role}</p>
            </div>
        </Suspense>
    );
};
```

## Cómo Funciona

1. Durante la inicialización del subárbol, cualquier llamada a `resource()` notifica al límite `<Suspense>` envolvente.
2. El límite rastrea promesas pendientes y muestra la interfaz de `fallback` mientras la cuenta de operaciones pendientes sea mayor que cero.
3. Una vez completadas todas las peticiones asíncronas, el límite muestra el árbol de componentes renderizado sin interrupciones.

## Referencia de Interfaz

Consulta [`SuspenseProps`](./types.md#suspenseprops) y [`Resource`](./types.md#resource) para detalles completos de interfaz.
