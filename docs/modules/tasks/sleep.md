---
title: sleep
description: Suspend execution without blocking executor threads through tyrus:tasks.
---

# sleep

`sleep` settles after the requested number of milliseconds without blocking an executor thread.

<SignatureBlock>sleep(ms: u64): Promise&lt;void&gt;</SignatureBlock>



<!-- @include: ../../.fragments/modules/tasks/sleep.md -->
It must be consumed with `await`, returned, or stored for an explicit later await.
