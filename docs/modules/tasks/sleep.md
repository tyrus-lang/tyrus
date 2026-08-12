---
title: sleep
description: Suspend execution without blocking executor threads through tyrus:tasks.
---

# sleep

`sleep` settles after the requested number of milliseconds without blocking an executor thread.

<!-- @include: ../../.fragments/modules/tasks/sleep.md -->

## Signature

<SignatureBlock>sleep(ms: u64): Promise&lt;void&gt;</SignatureBlock>

It must be consumed with `await`, returned, or stored for an explicit later await.
