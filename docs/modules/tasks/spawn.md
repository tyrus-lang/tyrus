---
title: spawn
description: Run an async task concurrently and get back a JoinHandle to await its result.
---

# spawn

`spawn` runs an `async` task concurrently with its caller and returns a `JoinHandle<T>` for it.

<SignatureBlock>spawn&lt;T&gt;(task: () =&gt; Promise&lt;T&gt;): JoinHandle&lt;T&gt;</SignatureBlock>

`JoinHandle<T>.join(): Promise<T>` resolves to the task's result. Like `Promise<T>`, `JoinHandle<T>` is a native type and never needs to be imported.

<!-- @include: ../../.fragments/modules/tasks/spawn.md -->
