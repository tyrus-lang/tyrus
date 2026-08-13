---
title: sleep
description: Suspende execução sem bloquear threads do executor através de tyrus:tasks.
---

# sleep

`sleep` resolve após a quantidade solicitada de milissegundos sem bloquear uma thread do executor.

<SignatureBlock>sleep(ms: u64): Promise&lt;void&gt;</SignatureBlock>



<!-- @include: ../../../.fragments/modules/tasks/sleep.md -->
A Promise deve ser consumida com `await`, retornada ou armazenada para um await posterior explícito.
