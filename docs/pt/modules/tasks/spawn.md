---
title: spawn
description: Executa uma tarefa async em paralelo e devolve um JoinHandle para aguardar o resultado.
---

# spawn

`spawn` executa uma tarefa `async` em paralelo com quem a chamou e devolve um `JoinHandle<T>` para ela.

<SignatureBlock>spawn&lt;T&gt;(task: () =&gt; Promise&lt;T&gt;): JoinHandle&lt;T&gt;</SignatureBlock>

`JoinHandle<T>.join(): Promise<T>` resolve para o resultado da tarefa. Assim como `Promise<T>`, `JoinHandle<T>` é um tipo nativo e nunca precisa ser importado.

<!-- @include: ../../../.fragments/modules/tasks/spawn.md -->
