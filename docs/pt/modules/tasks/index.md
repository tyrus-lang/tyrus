---
title: Tasks
description: Suspende funções assíncronas rsts sem bloquear threads do executor.
---

# Tasks

Importe utilitários de tarefas assíncronas de `rsts:tasks`.

## `sleep`

`sleep(ms: u64): Promise<void>` resolve após a quantidade solicitada de milissegundos sem bloquear uma thread do executor. A Promise deve ser consumida com `await`, retornada ou armazenada para um await posterior explícito.

<!-- @include: ../../../.fragments/modules/tasks/sleep.md -->
