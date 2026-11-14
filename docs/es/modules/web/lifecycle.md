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
    let [time, setTime] = signal<string>("Cargando...");

    onMount(() => {
        const update = () => {
            setTime(new Date().toLocaleTimeString());
        };
        update();
        const intervalId = setInterval(update, 1000);

        // Devolver una funcion de limpieza la registra automaticamente
        return () => {
            clearInterval(intervalId);
        };
    });

    return (
        <div class="clock-card">
            <span>Hora actual: {time}</span>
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
        <p>Ancho de ventana: {width}px</p>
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
