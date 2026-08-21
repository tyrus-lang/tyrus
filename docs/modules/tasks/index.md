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

## `channel`

`channel<T>(capacity?: usize): [Sender<T>, Receiver<T>]` creates a typed channel and returns its two owned endpoints. `Sender<T>.send(value: T): Promise<void>` and `Receiver<T>.recv(): Promise<T?>` move values between concurrent tasks; `trySend`/`tryRecv` are their non-waiting counterparts, and `Receiver<T>.close(): void` closes the channel. Like `Promise<T>` and `JoinHandle<T>`, `Sender<T>`/`Receiver<T>` are native types and never need to be imported.

<!-- @include: ../../.fragments/modules/tasks/channel.md -->

## `joinAll`

`joinAll<T>(handles: JoinHandle<T>[]): Promise<T[]>` waits for every handle in an array to settle, resolving to their results in the same order the handles were given, or rejecting with the first rejection it observes.

<!-- @include: ../../.fragments/modules/tasks/join-all.md -->

## `race`

`race<T>(handles: JoinHandle<T>[]): Promise<T>` resolves or rejects with whichever handle settles first, cooperatively cancelling every other handle through the same mechanism `cancel`/`JoinHandle<T>.abort()` use.

<!-- @include: ../../.fragments/modules/tasks/race.md -->

## `timeout`

`timeout<T>(ms: u64, task: Promise<T>): Promise<T>` races `task` against a deadline of `ms` milliseconds — adopting `task`'s outcome if it settles first, or rejecting and cooperatively cancelling `task` if the deadline elapses first.

<!-- @include: ../../.fragments/modules/tasks/timeout.md -->
