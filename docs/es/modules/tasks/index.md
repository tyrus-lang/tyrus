---
title: Tasks
description: Suspende funciones async de tyrus sin bloquear threads del executor.
---

# Tasks

`tyrus:tasks` provee cancelación cooperativa, retrasos sin bloqueo, creación de tareas concurrentes, canales tipados entre tareas, combinators para componer varias tareas juntas, y un mutex para proteger un valor compartido entre tareas.

## Imports

<SignatureBlock>import { cancel, sleep, spawn, channel, joinAll, race, timeout, Mutex } from "tyrus:tasks";</SignatureBlock>

## Elementos Exportados

| Elemento | Firma | Propósito |
|----------|-------|-----------|
| [`cancel`](./cancel.md) | `<T>(promise: Promise<T>, reason: string) => boolean` | Cancela cooperativamente una `Promise` pendiente. |
| [`sleep`](./sleep.md) | `(ms: u64) => Promise<void>` | Se resuelve tras un retraso sin bloquear una thread del executor. |
| [`spawn`](./spawn.md) | `<T>(task: () => Promise<T>) => JoinHandle<T>` | Ejecuta una tarea `async` en paralelo y retorna un handle para ella. |
| [`channel`](./channel.md) | `<T>(capacity?: usize) => [Sender<T>, Receiver<T>]` | Crea un canal tipado entre tareas concurrentes. |
| [`joinAll`](./join-all.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T[]>` | Espera a que cada handle de un array se asiente. |
| [`race`](./race.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T>` | Resuelve con el handle que se asienta primero, cancelando el resto. |
| [`timeout`](./timeout.md) | `<T>(ms: u64, task: Promise<T>) => Promise<T>` | Acota cuánto puede tardar una `Promise`. |
| [`Mutex`](./mutex.md) | `<T>(value: T) => Mutex<T>` | Protege el acceso exclusivo a un valor compartido entre tareas. |

`JoinHandle<T>`, al igual que `Promise<T>`, es un tipo nativo y nunca necesita importarse. `Sender<T>`/`Receiver<T>`, el par que retorna `channel`, y `MutexGuard<T>`, el propio tipo de retorno de `Mutex<T>.lock()`/`.tryLock()`, también son tipos nativos.
