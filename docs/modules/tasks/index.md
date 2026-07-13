---
title: Tasks
description: Suspend asynchronous rsts functions without blocking executor threads.
---

# Tasks

Import asynchronous task utilities from `rsts:tasks`.

## `sleep`

`sleep(ms: u64): Promise<void>` settles after the requested number of milliseconds without blocking an executor thread. It must be consumed with `await`, returned, or stored for an explicit later await.

<!-- @include: ../../.fragments/modules/tasks/sleep.md -->
