---
title: Tasks
description: Suspend asynchronous tyrus functions without blocking executor threads.
---

# Tasks

Import asynchronous task utilities from `tyrus:tasks`.

## `cancel`

`cancel<T>(promise: Promise<T>, reason: string): boolean` cooperatively changes a pending Promise to the cancelled state. It returns `true` only for the call that performs the transition; awaiting the cancelled Promise propagates `reason` through the normal asynchronous error path.

<!-- @include: ../../.fragments/modules/tasks/cancel.md -->

## `sleep`

`sleep(ms: u64): Promise<void>` settles after the requested number of milliseconds without blocking an executor thread. It must be consumed with `await`, returned, or stored for an explicit later await.

<!-- @include: ../../.fragments/modules/tasks/sleep.md -->

## `spawn`

`spawn<T>(task: () => Promise<T>): JoinHandle<T>` runs an `async` task concurrently with its caller and returns a `JoinHandle<T>` for it. `JoinHandle<T>.join(): Promise<T>` resolves to the task's result. Like `Promise<T>`, `JoinHandle<T>` is a native type and never needs to be imported.

<!-- @include: ../../.fragments/modules/tasks/spawn.md -->
