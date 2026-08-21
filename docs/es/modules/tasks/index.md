---
title: Tasks
description: Suspende funciones async de tyrus sin bloquear threads del executor.
---

# Tasks

Importa utilidades de tareas async desde `tyrus:tasks`.

## `cancel`

`cancel<T>(promise: Promise<T>, reason: string): boolean` cambia cooperativamente una Promise pendiente al estado cancelado. Retorna `true` solamente para la llamada que realiza la transición; esperar la Promise cancelada propaga `reason` por el flujo normal de error async.

<!-- @include: ../../../.fragments/modules/tasks/cancel.md -->

## `sleep`

`sleep(ms: u64): Promise<void>` se resuelve después de la cantidad solicitada de milisegundos sin bloquear una thread del executor. La Promise debe consumirse con `await`, retornarse o almacenarse para un await posterior explícito.

<!-- @include: ../../../.fragments/modules/tasks/sleep.md -->

## `spawn`

`spawn<T>(task: () => Promise<T>): JoinHandle<T>` ejecuta una tarea `async` en paralelo con quien la llamó y retorna un `JoinHandle<T>` para ella. `JoinHandle<T>.join(): Promise<T>` se resuelve al resultado de la tarea. Al igual que `Promise<T>`, `JoinHandle<T>` es un tipo nativo y nunca necesita importarse.

<!-- @include: ../../../.fragments/modules/tasks/spawn.md -->

## `channel`

`channel<T>(capacity?: usize): [Sender<T>, Receiver<T>]` crea un canal tipado y retorna sus dos extremos propios (owned). `Sender<T>.send(value: T): Promise<void>` y `Receiver<T>.recv(): Promise<T?>` mueven valores entre tareas concurrentes; `trySend`/`tryRecv` son sus contrapartes sin espera, y `Receiver<T>.close(): void` cierra el canal. Al igual que `Promise<T>` y `JoinHandle<T>`, `Sender<T>`/`Receiver<T>` son tipos nativos y nunca necesitan importarse.

<!-- @include: ../../../.fragments/modules/tasks/channel.md -->
