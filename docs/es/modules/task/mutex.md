---
title: Mutex
description: Protege el acceso exclusivo a un valor compartido entre tareas generadas concurrentemente.
---

# Mutex

`Mutex<T>` protege el acceso exclusivo a un valor compartido entre tareas generadas concurrentemente.

<SignatureBlock label="Firma">Mutex&lt;T&gt;(value: T): Mutex&lt;T&gt;</SignatureBlock>

`mutex.lock(): Promise<MutexGuard<T>>` espera el bloqueo y resuelve con un guard. `mutex.tryLock(): MutexGuard<T>?` nunca espera: resuelve de inmediato con el guard adquirido, o ningún valor si el bloqueo está en manos de otra parte.

`guard.value` lee y escribe el valor protegido directamente, en el lugar, incluyendo asignación compuesta (`guard.value += 1`). El bloqueo se libera cuando termina el bloque que declara el guard, o al final de la sentencia cuando el guard no recibe un nombre, así que no existe una llamada explícita de desbloqueo. Un `MutexGuard<T>` (o `MutexGuard<T>?` de `tryLock`) no puede seguir vivo a través de un `await`, ya que mantener un bloqueo a través de un punto de suspensión es una fuente común de deadlock e inanición (`E3034`).

Un payload es un valor que cada tarea puede poseer por sí sola: números, booleanos, strings, enums, y arrays, maps, sets, opcionales e interfaces hechos de ellos. Una función se rechaza, igual que un valor que pertenece a la tarea que lo abrió, como un `HttpServer` o un `ChildProcess` (`E3037`).

Para compartir un bloqueo entre varias tareas, decláralo como constante del módulo: una closure que captura un bloqueo local se queda con él, y la función ya no puede usarlo (`E0382`).

<!-- @include: ../../../.fragments/modules/task/mutex.md -->
