---
title: Tasks
description: Suspend asynchronous tyrus functions without blocking executor threads.
---

# Tasks

`tyrus:tasks` provides cooperative cancellation, non-blocking delays, concurrent task spawning, typed channels between tasks, combinators for composing multiple tasks together, and a mutex for protecting a value shared between tasks.

## Imports

<SignatureBlock>import { cancel, sleep, spawn, channel, joinAll, race, timeout, Mutex } from "tyrus:tasks";</SignatureBlock>

## Exported Items

| Item | Signature | Purpose |
|------|-----------|---------|
| [`cancel`](./cancel.md) | `<T>(promise: Promise<T>, reason: string) => boolean` | Cooperatively cancels a pending `Promise`. |
| [`sleep`](./sleep.md) | `(ms: u64) => Promise<void>` | Settles after a delay without blocking an executor thread. |
| [`spawn`](./spawn.md) | `<T>(task: () => Promise<T>) => JoinHandle<T>` | Runs an `async` task concurrently and returns a handle to it. |
| [`channel`](./channel.md) | `<T>(capacity?: usize) => [Sender<T>, Receiver<T>]` | Creates a typed channel between concurrent tasks. |
| [`joinAll`](./join-all.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T[]>` | Waits for every handle in an array to settle. |
| [`race`](./race.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T>` | Resolves with whichever handle settles first, cancelling the rest. |
| [`timeout`](./timeout.md) | `<T>(ms: u64, task: Promise<T>) => Promise<T>` | Bounds how long a `Promise` is allowed to take. |
| [`Mutex`](./mutex.md) | `<T>(value: T) => Mutex<T>` | Protects exclusive access to a value shared between tasks. |

`JoinHandle<T>`, like `Promise<T>`, is a native type and never needs to be imported. `Sender<T>`/`Receiver<T>`, the pair `channel` returns, and `MutexGuard<T>`, `Mutex<T>.lock()`/`.tryLock()`'s own return type, are native types too.
