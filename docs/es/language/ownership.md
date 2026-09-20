---
title: Ownership y Borrowing
description: Semántica de move, valores Copy, borrows inmutables y mutables, lifetimes, valores nullable e inicialización diferida.
---

# Ownership y Borrowing

Tyrus mantiene sintaxis TypeScript-like, pero aplica reglas de ownership inspiradas en Rust en tiempo de compilación.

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

Las llamadas de función pasan argumentos read-only sin consumir bindings comunes non-Copy del llamador, manteniendo APIs usuales cerca de TypeScript. Las referencias explícitas están disponibles cuando una API necesita exponer borrowing.

## Borrowing

<!-- @include: ../../.fragments/language/ownership/borrowing.md -->


Un préstamo puede tomar una parte del valor: `&basket.label` presta el campo. La referencia lee a través de `basket`, así que es `basket` lo que queda prestado, y asignarle mientras la referencia está viva se rechaza. Prestar dos campos distintos a la vez se rechaza por el mismo motivo, lo que es más estricto de lo necesario y nunca es incorrecto.

<!-- @include: ../../.fragments/language/ownership/borrowing-a-field.md -->
Puedes tener muchos borrows inmutables o un borrow mutable, nunca ambos al mismo tiempo. Los borrows temporales terminan al final del statement. Un borrow almacenado termina en el último punto en que su binding es mencionado, no en la llave de cierre: en cuanto nada vuelve a leer la referencia, el valor apuntado queda libre para ser asignado, prestado de forma mutable o movido, aunque el binding siga en scope. Una mención dentro del cuerpo de un bucle o capturada por una closure cuenta, y mantiene el borrow vivo mientras esa construcción pueda ejecutarse. Una mención dentro de un cuerpo de `defer` o `errdefer` mantiene el borrow vivo hasta la llave de cierre, dondequiera que esté escrito el finalizador, porque ahí es donde se ejecuta. Las referencias no pueden vivir más que el valor al que apuntan.

Dentro de una función `async` un préstamo se comporta igual, con una regla más: no puede seguir vivo en un `await`. Sostener uno a través de una suspensión se rechaza, "borrow `b` of `a` crosses `await`", y eso es justamente lo que hace baratos los préstamos ahí, ya que la máquina de estados guarda los bytes prestados en su frame y no libera ninguno.

## Valores Nullable

tyrus no tiene `undefined`, y el código de usuario no debe usar `null` como inicializador normal. Los valores nullable usan `T?`, campos opcionales, parámetros opcionales, fronteras externas, narrowing y `??`.

<!-- @include: ../../.fragments/language/ownership/nullable-values.md -->

Forced unwrap (`value!`) se desalienta intencionalmente y es diagnosticado por el tooling del lenguaje; prefiere narrowing explícito o valores fallback.

## Inicialización Diferida

<!-- @include: ../../.fragments/language/ownership/deferred-init.md -->

El compilador ejecuta definite-assignment analysis y rechaza leer un binding `let x: T;` antes de que todos los caminos lo asignen. Los bindings `const` deben inicializarse donde se declaran.
