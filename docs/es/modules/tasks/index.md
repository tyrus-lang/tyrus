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
