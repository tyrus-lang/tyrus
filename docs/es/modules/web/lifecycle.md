---
title: Ciclo de Vida (onMount y onCleanup)
description: Registre devoluciones de llamada de ciclo de vida y manejadores de limpieza reactiva en tyrus:web.
---

# onMount & onCleanup

`tyrus:web` proporciona primitivas de ciclo de vida diseñadas para aplicaciones reactivas de granularidad fina: `onMount` se ejecuta una única vez después de que el componente se monta en el DOM, y `onCleanup` se ejecuta cuando una computación reactiva se vuelve a evaluar o cuando el componente se desmonta.

## onMount

`onMount` programa una devolución de llamada para ejecutarse una sola vez tras el montaje del componente en el navegador. Es ideal para inicializar contextos de Canvas/WebGL, configurar escuchadores de eventos globales o iniciar cargas asíncronas iniciales de datos.

### Firma

```tyrus
function onMount<T>(fn: () => T): void
```

La devolución de llamada puede ser síncrona o asíncrona (`async () => Promise<void>`). Si devuelve una función de limpieza, esta se registra automáticamente para ejecutarse al desmontar.

### Ejemplo

```tyrus
import { WebDate, clearInterval, currentDate, onMount, setInterval, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            const now = currentDate();
            setTime(`${now.hour}:${now.minute}:${now.second}`);
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Returning a cleanup function automatically registers it
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Current time: {time}</span>
        </div>
    );
};
```

Los temporizadores creados mientras hay un ámbito reactivo activo se cancelan automáticamente al descartar ese ámbito. Esto incluye los temporizadores creados dentro de `onMount` y `effect`; llamar a `clearInterval` o `clearTimeout` antes también quita el temporizador de la lista de limpieza del ámbito, y un timeout libera su propiedad en cuanto se ejecuta.

Un temporizador pertenece al componente cuyo código lo creó. Cuando ese componente se elimina, sus temporizadores pendientes se cancelan y sus funciones nunca se ejecutan. Actualizar un componente en su lugar, como un elemento de lista conservado por su clave, no los cancela. Para una acción que deba durar más que el componente que la pidió, crea el temporizador en un componente que siga en la página y pasa la función hacia abajo:

<!-- @include: ../../../.fragments/modules/web/lifecycle/timer-owner.md -->

Los handlers DOM declarados con propiedades como `onClick` y `onInput` se ejecutan con el owner, el límite de errores y el contexto de Suspense capturados al renderizar el elemento. Los listeners, incluidos `bind:value` y `bind:checked`, se eliminan al descartar el owner. Se ignora cualquier evento pendiente de un owner ya descartado. Así, los recursos creados sincrónicamente por un handler, como `deviceOrientation`, siguen el ciclo de vida del componente sin limpieza manual.

```tyrus
import { deviceOrientation, getDeviceHeading, signal } from "tyrus:web";

const Compass = () => {
    const [heading, setHeading] = signal<f64>(getDeviceHeading());

    return (
        <button onClick={() => deviceOrientation((alpha) => setHeading(alpha))}>
            Start compass: {heading}
        </button>
    );
};
```

Los descartadores devueltos por `broadcastSubscribe`, `createIntersectionObserver`, `createResizeObserver`, `createMutationObserver`, `onShortcut`, `deviceOrientation`, `deviceMotion`, `onVisibilityChange`, `onOnlineChange`, `onClickOutside`, `onHover` y `createInfiniteScroll` se registran en el ámbito activo. Cada descartador es idempotente y puede llamarse antes de descartar el ámbito; las llamadas realizadas sin un ámbito activo deben ser descartadas explícitamente por quien las llama.

`onOnlineChange` comparte un listener `online` y otro `offline` entre las suscripciones activas. Sus callbacks se ejecutan con el owner, el límite de errores y el contexto de Suspense capturados al suscribirse, por lo que los recursos creados por el callback se descartan con ese owner. Si se llama sin un owner activo, devuelve un disposer manual y mantiene la suscripción hasta que se invoque.

```tyrus
import { isOnline, onOnlineChange, signal } from "tyrus:web";

const NetworkStatus = () => {
    const [online, setOnline] = signal<boolean>(isOnline());
    onOnlineChange((nextOnline: boolean): void => {
        setOnline(nextOnline);
    });

    return <p>Network: {online ? "Online" : "Offline"}</p>;
};
```

`createWebSocket` y `createWebSocketClient` cierran sus conexiones cuando se descarta el ámbito activo; sus emisores no hacen nada y se ignoran los callbacks tardíos. `createWorker` y `createSharedWorker` terminan el worker o cierran sus puertos, desactivan los emisores e ignoran los mensajes tardíos. `createWorkerPool` termina todos los workers, incluidos los ocupados, y resuelve las tareas en cola y activas con `Err(WebError)` al descartar su ámbito. `runWorkerTask` termina su worker y resuelve su promesa pendiente con `Err(WebError)` al descartar el ámbito; `createWorkerTaskQueue` resuelve las tareas en cola y activas con `Err(WebError)` y detiene los nuevos despachos. Las tareas de worker usan los códigos estables `ERR_WEB_WORKER_UNSUPPORTED`, `ERR_WEB_WORKER_CREATE_FAILED`, `ERR_WEB_WORKER_TASK_FAILED`, `ERR_WEB_WORKER_RESULT_SERIALIZE`, `ERR_WEB_WORKER_POOL_UNAVAILABLE` y `ERR_WEB_WORKER_DISPOSED`. `createBroadcastChannel` cierra el canal, desactiva el emisor e ignora los mensajes posteriores. Sin un ámbito activo, quien llama debe terminar estos recursos.

Cada componente funcional renderizado por `tyrus:web` se ejecuta bajo un ámbito hijo. Los effects, recursos y callbacks de `onCleanup` creados durante la llamada del componente pertenecen a ese ámbito. Cuando una rama reactiva como `Show` reemplaza el componente, su ámbito y sus effects anidados se descartan antes de renderizar el reemplazo.

`Show` y `Switch` descartan la rama activa cada vez que cambia su condición y crean un ámbito nuevo para la rama seleccionada. Al volver a seleccionar una rama ya mostrada, se crean nuevas instancias de componentes y se ejecutan de nuevo sus callbacks de montaje.

`requestAnimationFrame`, `requestIdleCallback`, `createEventSource`, `animateElement`, `createSpatialAudio` y `createA11yAnnouncer` también vinculan sus recursos del navegador al ámbito activo. Los callbacks de frame ejecutados liberan sus registros de limpieza; el descarte cancela callbacks pendientes, cierra flujos de eventos y contextos de audio, cancela animaciones y desactiva los anuncios. La región de accesibilidad compartida solo se elimina si la creó Tyrus y se descarta su último announcer propietario.

Los mensajes de `createWebSocket`, `createWebSocketClient`, `createEventSource`, `createWorker`, `createSharedWorker`, `createBroadcastChannel`, `broadcastSubscribe` y los callbacks de observadores se ejecutan con el ámbito, el límite de errores y el contexto de suspense que crearon el recurso. Los ámbitos descartados ignoran mensajes posteriores, y las limpiezas registradas por un callback de mensaje pertenecen a ese ámbito.

## onCleanup

`onCleanup` registra una devolución de llamada de descarte que se ejecuta cuando el ámbito reactivo circundante (como un `effect`) se vuelve a ejecutar o cuando el componente se desmonta.

### Firma

```tyrus
function onCleanup(fn: () => void): void
```

### Ejemplo

```tyrus
import { clearInterval, effect, onCleanup, setInterval, signal } from "tyrus:web";

export const Ticker = () => {
    const [delay, setDelay] = signal<i32>(1000);
    const [ticks, setTicks] = signal<i32>(0);

    effect(() => {
        const intervalId = setInterval(() => setTicks((previous: i32) => previous + 1), delay);

        onCleanup(() => {
            clearInterval(intervalId);
        });
    });

    return (
        <p>
            {ticks} ticks
            <button onClick={() => setDelay(250)}>Faster</button>
        </p>
    );
};
```

## Ciclo de vida de los owners de componentes

Cada componente funcional renderizado pertenece al owner de la rama del DOM que lo creó. Al reemplazar o quitar una rama de `<Show>`, `<Switch>` o `<Dynamic>`, se descartan sus effects y callbacks de cleanup; al seleccionarla de nuevo se crea un owner nuevo y un estado local nuevo para sus signals. Un `<For>` con clave conserva el owner y el estado local del componente de un elemento con la misma clave mientras actualiza sus props y su índice; al quitar la clave se descarta el owner. Las listas sin clave tratan las posiciones como identidad de los elementos y pueden reutilizar el estado por posición.
