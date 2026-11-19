---
title: Suspense
description: Coordina recursos asíncronos y muestra una interfaz de fallback durante la carga en tyrus:web.
---

# Suspense

`<Suspense>` coordina los recursos creados por `resource()` y las Promises devueltas por controladores de eventos, effects y callbacks `onMount` descendientes. Muestra la interfaz alternativa mientras haya trabajo pendiente registrado. Los boundaries anidados siguen a sus propios descendientes; un recurso interno no mantiene pendiente al boundary externo.

<SignatureBlock label="Firma">&lt;Suspense fallback={fallbackNode}&gt;{children}&lt;/Suspense&gt;</SignatureBlock>

## Uso

Envuelve subárboles asíncronos dentro de `<Suspense>` y proporciona un elemento `fallback` para mostrar mientras se cargan los datos:

```tyrus
import { Suspense, WebError, fetchJson, resource } from "tyrus:web";

interface UserProfileData {
    name: string;
    role: string;
}

const UserCardContent = () => {
    const [userResult] = resource((signal: unknown) => {
        return fetchJson<UserProfileData>("/api/user", signal);
    });
    const user: UserProfileData = userResult() onfail {
        return <p class="error">{user.message}</p>;
    };

    return (
        <div class="user-card">
            <h3>{user.name}</h3>
            <p>{user.role}</p>
        </div>
    );
};

export const UserCard = () => {
    return (
        <Suspense fallback={<p class="loading">Loading user profile...</p>}>
            <UserCardContent />
        </Suspense>
    );
};
```

## Cómo Funciona

1. Durante la inicialización de los hijos, `resource()` registra su solicitud inicial en el límite `<Suspense>` más cercano.
2. También se registran las Promises devueltas por controladores de eventos, effects y callbacks `onMount` descendientes, incluidas las operaciones iniciadas después del renderizado inicial. Una Promise rechazada devuelta por un effect se comunica al `ErrorBoundary` más cercano y finaliza la operación registrada por `Suspense`.
3. El límite muestra `fallback` mientras haya operaciones registradas pendientes y restaura el árbol hijo existente cuando todas terminan. El owner hijo permanece activo mientras está oculto para que la transición del fallback no destruya recursos; el owner del fallback se descarta cuando se elimina y el owner hijo se descarta al eliminar el límite.

Define el componente que llama a `resource()` como hijo de `<Suspense>`, como en el ejemplo, para que el límite esté activo durante la creación del recurso. También se registran sus llamadas a `refetch`. Las Promises separadas que no se devuelven desde un controlador de eventos, effect o callback `onMount` ni se registran mediante `resource()` no pueden observarse desde el límite y deben manejarse explícitamente. Cuando varias solicitudes se solapan, solo la más reciente puede actualizar el valor o el error del recurso; la solicitud anterior recibe una señal de cancelación. Llamar a `resource.mutate(value)` cancela la solicitud activa cuando es posible, confirma el valor local como dato correcto, borra el error e ignora cualquier resultado tardío de la solicitud cancelada. Al descartar el ámbito propietario del recurso se envía una señal de cancelación a la solicitud activa cuando `AbortController` está disponible y se impide que resultados posteriores actualicen sus señales. Los fetchers que devuelven `Promise<Result<T, WebError>>`, incluidos `fetchJson` y `postJson`, resuelven el recurso con un `Result`; usa `onfail` en el descriptor de acceso al recurso para mostrar un error de solicitud. Es un `Result::Err` resuelto, no una Promise rechazada, por lo que finaliza el seguimiento normalmente y debe manejarse con `onfail` o `match`. Lee `resource.status` como `"pending"`, `"success"`, `"error"` o `"cancelled"` para representar cada estado explícitamente. Llama a `resource.cancel()` para detener la solicitud activa sin notificar un error; el último valor sigue disponible y `refetch()` puede iniciar otra solicitud. `refetch` conserva el último valor exitoso durante la carga y después de un fallo, lo que permite mostrar datos anteriores junto a un indicador de actualización o un error. Los fetchers existentes sin parámetros siguen siendo compatibles; declara un parámetro `unknown` para pasar la señal a `fetchJson`, `postJson` o al trabajo asíncrono personalizado que admita cancelación. Si `AbortController` no está disponible, el valor enviado al fetcher no contiene señal y los resultados obsoletos se siguen ignorando, pero la operación no se puede cancelar.

## Referencia de Interfaz

Consulta [`SuspenseProps`](./types.md#suspenseprops) y [`Resource`](./types.md#resource) para detalles completos de interfaz.
