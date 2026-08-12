---
title: sleep
description: Suspende ejecución sin bloquear threads del executor a través de tyrus:tasks.
---

# sleep

`sleep` se resuelve después de la cantidad solicitada de milisegundos sin bloquear una thread del executor.

<!-- @include: ../../../.fragments/modules/tasks/sleep.md -->

## Firma

<SignatureBlock>sleep(ms: u64): Promise&lt;void&gt;</SignatureBlock>

La Promise debe consumirse con `await`, retornarse o almacenarse para un await posterior explícito.
