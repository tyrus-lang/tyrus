---
title: Mutex
description: Protect exclusive access to a shared value across concurrently spawned tasks.
---

# Mutex

`Mutex<T>` protects exclusive access to a value shared between concurrently spawned tasks.

<SignatureBlock label="Signature">Mutex&lt;T&gt;(value: T): Mutex&lt;T&gt;</SignatureBlock>

`mutex.lock(): Promise<MutexGuard<T>>` waits for the lock and resolves with a guard. `mutex.tryLock(): MutexGuard<T>?` never waits: it resolves immediately with the acquired guard, or no value if the lock is currently held elsewhere.

`guard.value` reads and writes the protected value directly, in place, including compound assignment (`guard.value += 1`). The lock releases when the block that declares the guard ends, or at the end of the statement when the guard is never given a name, so there is no explicit unlock call. A `MutexGuard<T>` (or `MutexGuard<T>?` from `tryLock`) must not still be alive across an `await`, since holding a lock across a suspension point is a common source of deadlock and starvation (`E3034`).

A payload is a value each task can own on its own: numbers, booleans, strings, enums, and arrays, maps, sets, optionals and interfaces made of them. A function is refused, and so is a value that belongs to the task that opened it, such as an `HttpServer` or a `ChildProcess` (`E3037`).

To share one lock between several tasks, declare it as a module constant: a closure that captures a local lock takes it, and the function can no longer use it (`E0382`).

<!-- @include: ../../.fragments/modules/task/mutex.md -->
