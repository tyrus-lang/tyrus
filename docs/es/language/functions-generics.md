---
title: Funciones, Closures y Generics
description: Arrow functions, valores de función, closures, funciones genéricas, constraints y monomorfización.
---

# Funciones, Closures y Generics

Tyrus ofrece arrow functions y valores de función nativos.

## Funciones

<!-- @include: ../../.fragments/language/functions-generics/functions.md -->

Las firmas de función incluyen tipos de parámetros y retorno. Los cuerpos de expresión retornan implícitamente. Una función non-`void` debe retornar un valor en todo camino alcanzable.

### Inferencia del Tipo de Retorno

El tipo de retorno de una arrow function puede omitirse cuando el cuerpo lo define. Todos los `return` deben coincidir en un único tipo, y una función sin valor devuelto devuelve `void`. `void` dice que no hay valor: no puede ser el tipo de una variable, un parámetro, un campo o un elemento, y el resultado de una llamada así no se puede guardar (`E3325`).

<!-- @include: ../../.fragments/language/functions-generics/return-inference.md -->

Cuando el cuerpo no define un único tipo, la función necesita la anotación. Esto ocurre con un objeto literal, cuya interfaz solo puede nombrar una anotación, y con retornos que no coinciden entre sí:

::: danger error
<!-- @include: ../../.fragments/language/functions-generics/err-return-inference.md -->
:::

Un valor junto a un `return;` vacío sugiere un tipo de retorno opcional, `T?`. Escribe siempre el tipo de retorno en una función cuyos llamadores no deberían tener que leer el cuerpo.

## Valores de Función

<!-- @include: ../../.fragments/language/functions-generics/function-values.md -->

Los valores de función pueden almacenarse y llamarse. Pueden capturar valores léxicos, sujetos a reglas de ownership y lifetime.

Una función nombrada es en sí misma un valor de primera clase: puede pasarse como argumento, asignarse a otro binding y usarse como callback de array. Un `const nombre = (…) => …` en el nivel superior declara una función nombrada, así que lo mismo aplica a ella.

<!-- @include: ../../.fragments/language/functions-generics/function-values-passing.md -->

Una función también puede devolver una función. El valor devuelto conserva su tipo de función, por lo que el binding que lo recibe sigue siendo invocable sin anotación.

<!-- @include: ../../.fragments/language/functions-generics/make-adder.md -->

La función devuelta también puede llamarse directamente, sin un binding intermedio. El callee pasa a ser una expresión, y no un nombre, así que no lleva una firma que consultar: su tipo es el contrato completo, y llamar algo que no es un valor de función da `E0618` con el rango en el callee.

<!-- @include: ../../.fragments/language/functions-generics/immediate-call.md -->

Las funciones pueden anidarse a cualquier profundidad: una closure captura de toda función que la rodea, y cada closure intermedia lleva consigo lo que mencionan las internas.

<!-- @include: ../../.fragments/language/functions-generics/nested-captures.md -->


Una función declarada dentro de otra acepta valores por defecto y parámetros opcionales como cualquier otra:

<!-- @include: ../../.fragments/language/functions-generics/local-functions.md -->

## Parámetros Mutables

<!-- @include: ../../.fragments/language/functions-generics/mutable-parameters.md -->

`mut` permite reasignación dentro del cuerpo de la función sin volver mutable el binding del llamador.

## Parámetros Rest

<!-- @include: ../../.fragments/language/functions-generics/rest-parameters.md -->

Un parámetro rest (`...nombre: T[]`) debe ser el último parámetro y recolecta los argumentos finales en un array. Acepta argumentos individuales, un `...spread` de un array existente, ningún argumento, y cualquier combinación junto a parámetros fijos iniciales. Los argumentos individuales se comprueban contra el tipo del elemento; un argumento spread se comprueba contra el tipo del array completo.

## Closures

<!-- @include: ../../.fragments/language/functions-generics/closures.md -->

Los valores de función usan una representación nativa de closure con puntero de función y puntero de entorno. Callbacks síncronos de arrays funcionales pueden capturar valores léxicos sin transferir ownership del recurso capturado.

### Qué Ve una Captura

Una closure que nunca sale de la función que la declaró captura los bindings mismos. Las lecturas ven el valor actual, las escrituras alcanzan el binding de afuera, y el estado se acumula entre llamadas:

<!-- @include: ../../.fragments/language/functions-generics/confined-capture.md -->

Una closure solo permanece dentro de su función cuando toda mención a ella es una llamada. Devolverla, pasarla como argumento, aliasarla con otro nombre o guardarla en cualquier lugar entrega su valor a algo que puede sobrevivir a la función, y entonces los bindings que capturó ya no existen cuando ella corre.

Una closure así captura una *copia*, tomada en el momento en que se construye. Leer una copia está bien definido. Escribirla no sirve de nada: la escritura cae en la copia, y nada de afuera puede observarla. Eso es `E0436`, anclado en la escritura misma:

<!-- @include: ../../.fragments/language/functions-generics/escaping-capture.md -->

::: tip
La corrección es devolver el valor en lugar de escribirlo, o guardar el estado compartido en un [`Mutex`](../modules/task/mutex.md) que ambos lados alcancen. Lo segundo es lo que necesita una task iniciada con [`spawn`](../modules/task/spawn.md), y la misma regla es lo que impide que una task comparta estado mutable con el código que la inició.
:::

Un binding del módulo no se copia: vive tanto como el programa, así que toda closure lo usa directamente.

<!-- @include: ../../.fragments/language/functions-generics/module-binding-capture.md -->

## Generics

<!-- @include: ../../.fragments/language/functions-generics/generics.md -->

Las funciones genéricas usan monomorfización nativa: el compilador emite una especialización LLVM por combinación concreta de tipos. La sustitución genérica funciona en arrays, referencias, opcionales y tipos de función.

### Restricciones

`T extends Named` acepta toda interfaz que tenga los campos de `Named`, con los mismos tipos, declare o no la relación. Quien llama no necesita importar la interfaz que nombra la restricción.

<!-- @include: ../../.fragments/language/functions-generics/constraints.md -->

Los argumentos de tipo se infieren de la llamada, también cuando el parámetro los envuelve, como en `Result<T, string>` o `Map<string, T>`, y una función genérica funciona igual cuando se importa desde otro módulo.
