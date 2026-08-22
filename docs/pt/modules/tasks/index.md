---
title: Tasks
description: Suspende funções assíncronas tyrus sem bloquear threads do executor.
---

# Tasks

`tyrus:tasks` fornece cancelamento cooperativo, atrasos sem bloqueio, criação de tarefas concorrentes, canais tipados entre tarefas, combinators para compor várias tarefas juntas, e um mutex para proteger um valor compartilhado entre tarefas.

## Imports

<SignatureBlock>import { cancel, sleep, spawn, channel, joinAll, race, timeout, Mutex } from "tyrus:tasks";</SignatureBlock>

## Itens Exportados

| Item | Assinatura | Finalidade |
|------|------------|------------|
| [`cancel`](./cancel.md) | `<T>(promise: Promise<T>, reason: string) => boolean` | Cancela cooperativamente uma `Promise` pendente. |
| [`sleep`](./sleep.md) | `(ms: u64) => Promise<void>` | Resolve após um atraso sem bloquear uma thread do executor. |
| [`spawn`](./spawn.md) | `<T>(task: () => Promise<T>) => JoinHandle<T>` | Executa uma tarefa `async` em paralelo e devolve um handle para ela. |
| [`channel`](./channel.md) | `<T>(capacity?: usize) => [Sender<T>, Receiver<T>]` | Cria um canal tipado entre tarefas concorrentes. |
| [`joinAll`](./join-all.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T[]>` | Espera cada handle de um array se estabelecer. |
| [`race`](./race.md) | `<T>(handles: JoinHandle<T>[]) => Promise<T>` | Resolve para o handle que se estabelecer primeiro, cancelando o resto. |
| [`timeout`](./timeout.md) | `<T>(ms: u64, task: Promise<T>) => Promise<T>` | Limita quanto tempo uma `Promise` pode levar. |
| [`Mutex`](./mutex.md) | `<T>(value: T) => Mutex<T>` | Protege acesso exclusivo a um valor compartilhado entre tarefas. |

`JoinHandle<T>`, assim como `Promise<T>`, é um tipo nativo e nunca precisa ser importado. `Sender<T>`/`Receiver<T>`, o par que `channel` devolve, e `MutexGuard<T>`, o próprio tipo de retorno de `Mutex<T>.lock()`/`.tryLock()`, também são tipos nativos.
