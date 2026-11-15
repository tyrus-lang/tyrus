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
import { onMount, signal } from "tyrus:web";

export const Clock = () => {
    let [time, setTime] = signal<string>("Loading...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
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

## onCleanup

`onCleanup` registra una devolución de llamada de descarte que se ejecuta cuando el ámbito reactivo circundante (como un `effect`) se vuelve a ejecutar o cuando el componente se desmonta.

### Firma

```tyrus
function onCleanup(fn: () => void): void
```

### Ejemplo

```tyrus
import { effect, onCleanup, signal } from "tyrus:web";

export const WindowTracker = () => {
    let [width, setWidth] = signal<i32>(0);

    effect(() => {
        const handleResize = () => {
            setWidth(window.innerWidth as i32);
        };
        window.addEventListener("resize", handleResize);

        onCleanup(() => {
            window.removeEventListener("resize", handleResize);
        });
    });

    return (
        <p>Window width: {width}px</p>
    );
};
```

## Temporizadores y Utilidades

El módulo `tyrus:web` exporta temporizadores del navegador y utilidades de página directamente:

| Función | Firma | Descripción |
|---------|-------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Ejecuta repetidamente una función con un retraso de tiempo fijo entre cada llamada. |
| `clearInterval` | `(id: i32) => void` | Cancela una acción temporizada establecida previamente por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Establece un temporizador que ejecuta una función una vez tras expirar el tiempo. |
| `clearTimeout` | `(id: i32) => void` | Cancela un timeout establecido previamente por `setTimeout`. |
| `setTitle` | `(title: string) => void` | Actualiza el título del documento en el navegador (`document.title`). |
| `setMeta` | `(name: string, content: string) => void` | Establece o actualiza una etiqueta `<meta>` en el `<head>` del documento. |
| `getStorageItem` | `(key: string) => string?` | Lee una entrada de `localStorage` del navegador. |
| `setStorageItem` | `(key: string, value: string) => void` | Escribe una entrada en `localStorage` del navegador. |
| `removeStorageItem` | `(key: string) => void` | Elimina una entrada de `localStorage` del navegador. |
| `clearStorage` | `() => void` | Limpia todas las entradas de `localStorage` del navegador. |
| `getSessionItem` | `(key: string) => string?` | Lee una entrada de `sessionStorage` del navegador. |
| `setSessionItem` | `(key: string, value: string) => void` | Escribe una entrada en `sessionStorage` del navegador. |
| `removeSessionItem` | `(key: string) => void` | Elimina una entrada de `sessionStorage` del navegador. |
| `clearSession` | `() => void` | Limpia todas las entradas de `sessionStorage` del navegador. |
| `getCookie` | `(name: string) => string?` | Lee el valor de una cookie desde `document.cookie`. |
| `setCookie` | `(name: string, value: string) => void` | Escribe una cookie en `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Elimina una cookie fijando su caducidad en el pasado. |
| `clipboardWriteText` | `(text: string) => Promise<void>` | Escribe texto de forma asíncrona en el portapapeles del sistema. |
| `clipboardReadText` | `() => Promise<string>` | Lee texto de forma asíncrona desde el portapapeles del sistema. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Encola una función de retorno antes del siguiente repintado del navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela una solicitud de fotograma de animación programada previamente. |
| `performanceNow` | `() => f64` | Devuelve una marca de tiempo de alta resolución en milisegundos. |
| `scrollTo` | `(x: i32, y: i32) => void` | Desplaza la ventana a un conjunto específico de coordenadas. |
| `scrollBy` | `(x: i32, y: i32) => void` | Desplaza el documento en la ventana la cantidad especificada. |
| `isOnline` | `() => boolean` | Devuelve true si el navegador tiene conectividad de red. |
| `vibrate` | `(durationMs: i32) => boolean` | Hace vibrar el dispositivo si el hardware lo soporta. |
