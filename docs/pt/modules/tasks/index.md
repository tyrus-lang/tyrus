---
title: Tasks
description: Suspende funções assíncronas tyrus sem bloquear threads do executor.
---

# Tasks

Importe utilitários de tarefas assíncronas de `tyrus:tasks`.

## `cancel`

`cancel<T>(promise: Promise<T>, reason: string): boolean` altera cooperativamente uma Promise pendente para o estado cancelado. Retorna `true` apenas para a chamada que realiza a transição; aguardar a Promise cancelada propaga `reason` pelo fluxo normal de erro assíncrono.

<!-- @include: ../../../.fragments/modules/tasks/cancel.md -->

## `sleep`

`sleep(ms: u64): Promise<void>` resolve após a quantidade solicitada de milissegundos sem bloquear uma thread do executor. A Promise deve ser consumida com `await`, retornada ou armazenada para um await posterior explícito.

<!-- @include: ../../../.fragments/modules/tasks/sleep.md -->

## `spawn`

`spawn<T>(task: () => Promise<T>): JoinHandle<T>` executa uma tarefa `async` em paralelo com quem a chamou e devolve um `JoinHandle<T>` para ela. `JoinHandle<T>.join(): Promise<T>` resolve para o resultado da tarefa. Assim como `Promise<T>`, `JoinHandle<T>` é um tipo nativo e nunca precisa ser importado.

<!-- @include: ../../../.fragments/modules/tasks/spawn.md -->

## `channel`

`channel<T>(capacity?: usize): [Sender<T>, Receiver<T>]` cria um canal tipado e devolve suas duas pontas próprias (owned). `Sender<T>.send(value: T): Promise<void>` e `Receiver<T>.recv(): Promise<T?>` movem valores entre tarefas concorrentes; `trySend`/`tryRecv` são suas contrapartes sem espera, e `Receiver<T>.close(): void` fecha o canal. Assim como `Promise<T>` e `JoinHandle<T>`, `Sender<T>`/`Receiver<T>` são tipos nativos e nunca precisam ser importados.

<!-- @include: ../../../.fragments/modules/tasks/channel.md -->

## `joinAll`

`joinAll<T>(handles: JoinHandle<T>[]): Promise<T[]>` espera cada handle de um array se estabelecer, resolvendo para seus resultados na mesma ordem em que os handles foram passados, ou rejeitando com a primeira rejeição que observa.

<!-- @include: ../../../.fragments/modules/tasks/join-all.md -->

## `race`

`race<T>(handles: JoinHandle<T>[]): Promise<T>` resolve ou rejeita para o handle que se estabelecer primeiro, cancelando cooperativamente todo o resto através do mesmo mecanismo de `cancel`/`JoinHandle<T>.abort()`.

<!-- @include: ../../../.fragments/modules/tasks/race.md -->

## `timeout`

`timeout<T>(ms: u64, task: Promise<T>): Promise<T>` corre `task` contra um prazo de `ms` milissegundos — adotando o resultado de `task` se ele se estabelecer primeiro, ou rejeitando e cancelando `task` cooperativamente se o prazo se esgotar primeiro.

<!-- @include: ../../../.fragments/modules/tasks/timeout.md -->
