---
title: Workers y Mensajería
description: Ejecute trabajo en workers en segundo plano y envíe mensajes entre pestañas en tyrus:web.
---

# Workers y Mensajería

Estas funciones sacan trabajo del hilo de la página y llevan mensajes entre pestañas del mismo origen.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `createWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (data: string) => void` | Crea un hilo dedicado de Web Worker y devuelve la funcion postMessage. |
| `runWorkerTask` | `(workerScriptUrl: string, payloadJson: string) => Promise<Result<string, WebError>>` | Despacha una tarea a un Web Worker dedicado y devuelve el resultado JSON o un error estructurado del worker. |
| `createWorkerPool` | `(workerScriptUrl: string, poolSize?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Gestiona un pool round-robin de Web Workers reutilizables; los fallos se resuelven como `Err(WebError)`. |
| `createWorkerTaskQueue` | `(workerUrl: string, concurrency?: i32) => (taskPayload: string) => Promise<Result<string, WebError>>` | Despacha tareas paralelas mediante Web Workers y comunica fallos con `Result`. |
| `createSharedWorker` | `(scriptUrl: string, onMessage: (msg: string) => void) => (msg: string) => void` | Conecta con hilo de worker compartido accesible entre multiples pestanas o ventanas. |
| `broadcastPost` | `(channel: string, message: string) => void` | Emite un mensaje a todas las pestañas en el canal indicado. |
| `broadcastSubscribe` | `(channel: string, handler: (message: string) => void) => () => void` | Se suscribe a mensajes en un canal de difusión con limpieza automática. |
| `createBroadcastChannel` | `(channelName: string, onMessage: (msg: string) => void) => (msg: string) => void` | Establece canal de comunicacion entre pestanas transmitiendo mensajes en el mismo origen. |
