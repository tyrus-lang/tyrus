---
title: Temporizadores y Planificación
description: Ejecute código tras un retraso, en intervalos, antes del siguiente cuadro o cuando el navegador está inactivo en tyrus:web.
---

# Temporizadores y Planificación

Estas funciones planifican trabajo en la página: una vez tras un retraso, de forma repetida, antes del siguiente cuadro o cuando el navegador está inactivo. Un temporizador pertenece al componente cuyo código lo creó, como se describe en [onMount & onCleanup](./lifecycle.md).

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `setInterval` | `(fn: () => void, ms: i32) => i32` | Ejecuta repetidamente una función con un retraso de tiempo fijo entre cada llamada. |
| `clearInterval` | `(id: i32) => void` | Cancela una acción temporizada establecida previamente por `setInterval`. |
| `setTimeout` | `(fn: () => void, ms: i32) => i32` | Establece un temporizador que ejecuta una función una vez tras expirar el tiempo. |
| `clearTimeout` | `(id: i32) => void` | Cancela un timeout establecido previamente por `setTimeout`. |
| `requestAnimationFrame` | `(fn: () => void) => i32` | Encola una función de retorno antes del siguiente repintado del navegador. |
| `cancelAnimationFrame` | `(id: i32) => void` | Cancela una solicitud de fotograma de animación programada previamente. |
| `requestIdleCallback` | `(fn: () => void) => i32` | Pone en cola una tarea de baja prioridad durante periodos de inactividad del navegador. |
| `cancelIdleCallback` | `(id: i32) => void` | Cancela una tarea inactiva programada previamente. |
| `createIdleCallback` | `(onIdle: (timeRemaining: f64) => void, timeoutMs?: i32) => () => void` | Pospone tareas de baja prioridad a periodos inactivos del navegador via requestIdleCallback. |
| `sleep` | `(ms: i32) => Promise<void>` | Pausa la ejecucion asincrona durante el numero especificado de milisegundos. |
| `performanceNow` | `() => f64` | Devuelve una marca de tiempo de alta resolución en milisegundos. |
| `performanceMark` | `(markName: string) => void` | Crea una marca temporal en la linea de tiempo de rendimiento del navegador. |
| `performanceMeasure` | `(measureName: string, startMark?: string, endMark?: string) => f64` | Mide la duracion transcurrida entre marcas de rendimiento en milisegundos. |
| `clearPerformanceMarks` | `(name?: string) => void` | Borra las marcas de rendimiento almacenadas de la memoria del navegador. |
| `clearPerformanceMeasures` | `(name?: string) => void` | Borra las medidas de rendimiento almacenadas de la memoria del navegador. |
| `createDebounceDispatcher` | `(delayMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Pospone ejecucion de eventos de cadena hasta que transcurra periodo de inactividad en milisegundos. |
| `createThrottleDispatcher` | `(intervalMs: i32, onTrigger: (arg: string) => void) => (arg: string) => void` | Limita tasa de eventos de cadena ejecutando a lo sumo una vez por intervalo de milisegundos. |
| `createIdleTimer` | `(timeoutMs: i32, onIdle: () => void, onActive?: () => void) => () => void` | Activa callback de inactividad tras duracion especificada sin interaccion. |
| `createFps` | `(onFps: (fps: i32) => void) => () => void` | Mide la tasa de cuadros de renderizado y reporta FPS cada segundo. |
| `createFpsMeter` | `(onFpsUpdate: (fps: i32) => void) => () => void` | Mide tasa de fotogramas de renderizado mediante requestAnimationFrame emitiendo fotogramas por segundo. |
| `computeMetrics` | `(numbersJson: string) => string` | Calcula métricas estadísticas (media, desviación estándar, mínimo, máximo, mediana, p95, p99) en JSON, omite valores no finitos y usa percentiles por el método nearest-rank. Las entradas no válidas o vacías devuelven `{}`. |
| `createAdaptiveRate` | `(baseIntervalMs: i32, onTick: () => void) => () => void` | Usa 2,5 veces el intervalo base cuando la batería está por debajo del 20 % y no se está cargando; al descartarlo cancela el trabajo pendiente, incluso una consulta de batería en curso. |
