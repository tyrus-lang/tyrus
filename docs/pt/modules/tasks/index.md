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
