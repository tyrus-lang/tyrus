---
title: Ownership y Borrowing
description: Semántica de move, valores Copy, borrows inmutables y mutables, lifetimes, valores nullable e inicialización diferida.
---

# Ownership y Borrowing

Tyrus aplica reglas de ownership en tiempo de compilación con una sintaxis concisa.

## Move y Copy

Valores non-Copy como `string` se mueven en asignación. El binding original queda inválido después del move.

::: danger error
<!-- @include: ../../.fragments/language/ownership/move-copy.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/moved-value-diagnostic.md -->
:::

Valores primitivos como `i32`, `i64`, `f32`, `f64` y `boolean` son Copy y siguen siendo utilizables después de la asignación.

<!-- @include: ../../.fragments/language/ownership/copy-primitives.md -->

Las llamadas de función pasan argumentos read-only sin consumir bindings comunes non-Copy del llamador, manteniendo API concisas. Las referencias explícitas están disponibles cuando una API necesita exponer borrowing.

### Mover un campo

Leer un elemento, como en `const first = items[0];`, no lo mueve fuera del array. El binding conserva el valor leído: reemplazar el elemento, eliminarlo o asignar un nuevo array a `items` después no cambia `first`. Un valor asignado a un binding declarado fuera del bloque actual también sigue siendo válido cuando el bloque termina.

Asociar un campo non-Copy a un binding, como en `const path = current.pathname;`, mueve ese campo fuera de `current`. Los demás campos siguen siendo utilizables, pero `current` en su conjunto no: pasar `&current` o llamar a un método suyo después es `E0382`, que señala el uso y marca la expresión que movió el campo. Leer un campo en su lugar, como argumento de `print`, en una template string o como texto JSX, no lo mueve. Para mantener utilizable el valor completo, tome prestado el campo en lugar de moverlo; el editor lo ofrece como Quick Fix:

<!-- @include: ../../.fragments/language/ownership/moving-a-field.md -->

### Los closures poseen lo que capturan

Un closure que puede sobrevivir a la función que lo crea toma posesión de todo binding non-Copy que menciona, así que el binding se mueve cuando se crea el closure. Usarlo después es `E0382`, con la mención dentro del closure marcada como la captura. Use el binding antes de crear el closure, o dé al closure su propia copia:

<!-- @include: ../../.fragments/language/ownership/closure-captures.md -->

Un closure al que toda mención solo llama permanece dentro de su función y, por eso, toma prestado: lee y escribe los propios bindings, que siguen siendo utilizables después de crearlo. Lo mismo vale para el callback de un método de array, como `forEach`. Un closure captura de toda función que lo rodea, a cualquier profundidad.

## Borrowing

<!-- @include: ../../.fragments/language/ownership/borrowing.md -->


Un préstamo puede tomar una parte del valor: `&basket.label` presta el campo. La referencia lee a través de `basket`, así que es `basket` lo que queda prestado, y asignarle mientras la referencia está viva se rechaza. Prestar dos campos distintos a la vez se rechaza por el mismo motivo, lo que es más estricto de lo necesario y nunca es incorrecto.

<!-- @include: ../../.fragments/language/ownership/borrowing-a-field.md -->
Puedes tener muchos borrows inmutables o un borrow mutable, nunca ambos al mismo tiempo. Los borrows temporales terminan al final del statement. Un borrow almacenado termina en el último punto en que su binding es mencionado, no en la llave de cierre: en cuanto nada vuelve a leer la referencia, el valor apuntado queda libre para ser asignado, prestado de forma mutable o movido, aunque el binding siga en scope. Una mención dentro del cuerpo de un bucle o capturada por una closure cuenta, y mantiene el borrow vivo mientras esa construcción pueda ejecutarse. Una mención dentro de un cuerpo de `defer` o `errdefer` mantiene el borrow vivo hasta la llave de cierre, dondequiera que esté escrito el finalizador, porque ahí es donde se ejecuta. Las referencias no pueden vivir más que el valor al que apuntan.

Dentro de una función `async` un préstamo se comporta igual, con una regla más: no puede seguir vivo en un `await`. Sostener uno a través de una suspensión se rechaza, "borrow `b` of `a` crosses `await`", y eso es justamente lo que hace baratos los préstamos ahí, ya que la máquina de estados guarda los bytes prestados en su frame y no libera ninguno.

### Escribir a Través de una Referencia Mutable

Un parámetro o binding `&mut T` apunta al valor que toma prestado, así que toda escritura a través de él llega a ese valor: asignarle, asignar a uno de sus campos o elementos, llamar a un método que modifica, como `push`, o reemplazarlo entero. Para esto el parámetro no necesita `mut`, ya que `mut` solo hace escribible la copia propia de la función. Un binding `&mut` se pasa tal como está, como en `transfer(account, 5)` dentro de una función que recibió `account: &mut Account`. Asignar a un binding `&mut T` requiere un valor de tipo `T`.

<!-- @include: ../../.fragments/language/ownership/writing-through-a-mutable-reference.md -->

Una referencia compartida `&T` solo lee: escribir a través de ella es `E0384`, incluso cuando el parámetro se declara `mut`. Declárala como `&mut T` y toma prestado el valor con `&mut` para cambiarlo.

::: danger error
<!-- @include: ../../.fragments/language/ownership/writing-through-a-shared-reference.md -->
:::

Una referencia `&mut` necesita un lugar donde escribir: una variable, un campo o un elemento. Tomar prestado el resultado de una expresión, como una llamada o un ternario, es `E3316`. Guarda el valor en una variable y toma prestada esa variable.

Una closure que solo se ejecuta dentro de la función que recibió la referencia, como una asociada a un `const` y llamada allí mismo, escribe a través de ella como cualquier otro código. Una closure que puede vivir más que la función, porque se retorna o se almacena, no puede capturar una referencia `&mut`, lo que es `E3317`:

::: danger error
<!-- @include: ../../.fragments/language/ownership/mutable-reference-captured-by-a-closure.md -->
:::

## Non-Lexical Lifetimes (NLL)

Tyrus implementa Non-Lexical Lifetimes (NLL). En lugar de mantener los préstamos activos hasta la llave de cierre del bloque léxico (`}`), el borrow checker construye un Grafo de Flujo de Control (CFG) y utiliza análisis de liveness retrógrado (backward) para liberar préstamos inmediatamente después de su último uso real.

### Préstamo Mutable Seguido de Mutación

Un préstamo mutable libera la variable original tan pronto como la referencia ya no se lee:

<!-- @include: ../../.fragments/language/ownership/nll-mutable-borrow.md -->

Sin NLL, `r` permanecería activo hasta el final del bloque léxico, rechazando `x += 1`.

### Préstamos Dentro de Ramas Condicionales

Los préstamos tomados dentro de un bloque `if` expiran cuando la rama termina o deja de utilizarlos, liberando la variable en el scope exterior:

<!-- @include: ../../.fragments/language/ownership/nll-conditional-branches.md -->

### Move Después de Préstamo

Tan pronto como una referencia prestada ya no se accede, el valor original se puede mover o consumir normalmente:

<!-- @include: ../../.fragments/language/ownership/nll-move-after-borrow.md -->

### Asignación a Través de una Referencia

Una referencia mutable sigue apuntando al valor del que se creó. Asignarle escribe en ese valor, así que un binding para otro destino es una nueva referencia:

<!-- @include: ../../.fragments/language/ownership/nll-reassignment.md -->

### Prevención de Escape de Referencias

NLL solo acorta tiempos de vida donde es seguro; nunca extiende el tiempo de vida más allá del valor original. Retornar o almacenar referencias a variables locales cuyo scope termina sigue estando estrictamente prohibido:

::: danger error
<!-- @include: ../../.fragments/language/ownership/nll-escape-prevention.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/nll-escape-prevention-diagnostic.md -->
:::

### Cambiar una colección prestada

Una referencia a un elemento y un callback que visita los elementos necesitan que la colección siga como está. Cambiarla mientras alguno de los dos está en uso se rechaza con `E0506`:

::: danger error
<!-- @include: ../../.fragments/language/ownership/borrowed-collection.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/visited-collection.md -->
:::

Un bucle `for...of` puede cambiar su propio array: visita los elementos que el array tenía cuando empezó el bucle.

<!-- @include: ../../.fragments/language/ownership/visited-collection-fixed.md -->

Una referencia pasada a una función queda prestada solo hasta que la llamada retorna, salvo que la función devuelva una referencia a ella:

<!-- @include: ../../.fragments/language/ownership/loan-ends-with-call.md -->

## Valores Nullable

tyrus no tiene `undefined`, y el código de usuario no debe usar `null` como inicializador normal. Los valores nullable usan `T?`, campos opcionales, parámetros opcionales, fronteras externas, narrowing y `??`.

<!-- @include: ../../.fragments/language/ownership/nullable-values.md -->

Forced unwrap (`value!`) se desalienta intencionalmente y es diagnosticado por el tooling del lenguaje; prefiere narrowing explícito o valores fallback.

## Inicialización Diferida

<!-- @include: ../../.fragments/language/ownership/deferred-init.md -->

El compilador ejecuta definite-assignment analysis y rechaza leer un binding `let x: T;` antes de que todos los caminos lo asignen. Los bindings `const` deben inicializarse donde se declaran.
