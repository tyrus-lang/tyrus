---
title: Mutex
description: Protege acesso exclusivo a um valor compartilhado entre tarefas geradas concorrentemente.
---

# Mutex

`Mutex<T>` protege acesso exclusivo a um valor compartilhado entre tarefas geradas concorrentemente.

<SignatureBlock label="Assinatura">Mutex&lt;T&gt;(value: T): Mutex&lt;T&gt;</SignatureBlock>

`mutex.lock(): Promise<MutexGuard<T>>` aguarda a trava e resolve com um guard. `mutex.tryLock(): MutexGuard<T>?` nunca aguarda: resolve imediatamente com o guard adquirido, ou nenhum valor se a trava estiver presa em outro lugar.

`guard.value` lê e escreve o valor protegido diretamente, no lugar, incluindo atribuição composta (`guard.value += 1`). A trava é liberada quando termina o bloco que declara o guard, ou no fim da instrução quando o guard não recebe um nome, então não existe uma chamada explícita de destravamento. Um `MutexGuard<T>` (ou `MutexGuard<T>?` de `tryLock`) não pode continuar vivo através de um `await`, já que segurar uma trava através de um ponto de suspensão é uma fonte comum de deadlock e starvation (`E3034`).

Um payload é um valor que cada tarefa pode possuir sozinha: números, booleanos, strings, enums, e arrays, maps, sets, opcionais e interfaces feitos deles. Uma função é recusada, assim como um valor que pertence à tarefa que o abriu, como um `HttpServer` ou um `ChildProcess` (`E3037`).

Para compartilhar uma trava entre várias tarefas, declare-a como constante do módulo: uma closure que captura uma trava local fica com ela, e a função não pode mais usá-la (`E0382`).

<!-- @include: ../../../.fragments/modules/task/mutex.md -->
