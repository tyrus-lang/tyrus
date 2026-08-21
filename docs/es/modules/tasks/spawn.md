---
title: spawn
description: Ejecuta una tarea async en paralelo y obtiene un JoinHandle para esperar su resultado.
---

# spawn

`spawn` ejecuta una tarea `async` en paralelo con quien la llamó y retorna un `JoinHandle<T>` para ella.

<SignatureBlock>spawn&lt;T&gt;(task: () =&gt; Promise&lt;T&gt;): JoinHandle&lt;T&gt;</SignatureBlock>

`JoinHandle<T>.join(): Promise<T>` se resuelve al resultado de la tarea. Al igual que `Promise<T>`, `JoinHandle<T>` es un tipo nativo y nunca necesita importarse.

<!-- @include: ../../../.fragments/modules/tasks/spawn.md -->
