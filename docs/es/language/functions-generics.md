---
title: Funciones, Closures y Generics
description: Arrow functions, valores de función, closures, funciones genéricas, constraints y monomorfización.
---

# Funciones, Closures y Generics

tyrus usa arrow functions estilo TypeScript y valores de función nativos.

## Funciones

<!-- @include: ../../.fragments/language/functions-generics/functions.md -->

Las firmas de función incluyen tipos de parámetros y retorno. Los cuerpos de expresión retornan implícitamente. Una función non-`void` debe retornar un valor en todo camino alcanzable.

## Evaluación en Tiempo de Compilación

`comptime(expresión)` evalúa una expresión determinista durante la compilación y reemplaza el wrapper por un literal común en el programa generado. Puede evaluar literals directamente o llamar una `comptime function` o arrow `comptime const` explícitamente elegible. La misma función cualificada sigue pudiendo llamarse normalmente en runtime.

<!-- @include: ../../.fragments/language/functions-generics/comptime.md -->

### Funciones Elegibles

El destino de una llamada en tiempo de compilación debe usar `comptime function nombre(...)` o `comptime const nombre = (...) => ...`. El código elegible puede usar bindings locales, condicionales, loops, recursión, `break`, `continue`, arrays, tuples, records, enums y aritmética determinista. No puede leer estado externo mutable, llamar una función común o nativa, realizar I/O, usar tiempo o aleatoriedad, lanzar o capturar errores, usar `async`/`await` ni crear un valor con identidad de runtime. Una arrow de compilación solo puede capturar constantes que también puedan evaluarse durante la compilación.

### Valores y Límites

Los resultados de compilación pueden ser booleans, enteros, valores de punto flotante compatibles, decimals, chars, strings, `void`, arrays, tuples, records y enums cuyo contenido también sea un valor de compilación. Closures, valores de función, referencias, promises, regexes, `Map`, `Set` y recursos nativos se rechazan. Cada wrapper tiene límites deterministas de 1.000.000 de pasos de evaluación, 256 llamadas anidadas, 65.536 elementos estructurales y 16 MiB de valores temporales y materializados.

### Feedback en el Editor

Pasa el cursor sobre la keyword `comptime` para ver el tipo evaluado y un resumen limitado del valor. Los fallos señalan su causa exacta e incluyen el wrapper y el rastro de llamadas como información relacionada. Cuando una expresión es válida en runtime pero no es elegible para evaluación durante la compilación, el editor puede eliminar el wrapper con el Quick Fix `Evaluate this expression at runtime`.

## Valores de Función

<!-- @include: ../../.fragments/language/functions-generics/function-values.md -->

Los valores de función pueden almacenarse y llamarse. Pueden capturar valores léxicos, sujetos a reglas de ownership y lifetime.

Una función nombrada es en sí misma un valor de primera clase: puede pasarse como argumento, asignarse a otro binding y usarse como callback de array. Un `const nombre = (…) => …` en el nivel superior declara una función nombrada, así que lo mismo aplica a ella.

<!-- @include: ../../.fragments/language/functions-generics/function-values-passing.md -->

Una función también puede devolver una función. El valor devuelto conserva su tipo de función, por lo que el binding que lo recibe sigue siendo invocable sin anotación.

<!-- @include: ../../.fragments/language/functions-generics/make-adder.md -->

La función devuelta también puede llamarse directamente, sin un binding intermedio. El callee pasa a ser una expresión, y no un nombre, así que no lleva una firma que consultar: su tipo es el contrato completo, y llamar algo que no es un valor de función da `E0618` con el rango en el callee.

<!-- @include: ../../.fragments/language/functions-generics/immediate-call.md -->

::: warning La captura de dos niveles aún no está soportada
Una closure que captura un binding de dos niveles arriba, como en `(a) => (b) => (c) => a + b + c`, es rechazada por la closure conversion. `tyrus check` hoy la acepta y la generación de código falla después, así que el fallo aparece en el build y no en la comprobación.
:::


## Parámetros Mutables

<!-- @include: ../../.fragments/language/functions-generics/mutable-parameters.md -->

`mut` permite reasignación dentro del cuerpo de la función sin volver mutable el binding del llamador.

## Parámetros Rest

<!-- @include: ../../.fragments/language/functions-generics/rest-parameters.md -->

Un parámetro rest (`...nombre: T[]`) debe ser el último parámetro y recolecta los argumentos finales en un array. Acepta argumentos individuales, un `...spread` de un array existente, ningún argumento, y cualquier combinación junto a parámetros fijos iniciales. Los argumentos individuales se comprueban contra el tipo del elemento; un argumento spread se comprueba contra el tipo del array completo.

## Closures

<!-- @include: ../../.fragments/language/functions-generics/closures.md -->

Los valores de función usan una representación nativa de closure con puntero de función y puntero de entorno. Callbacks síncronos de arrays funcionales pueden capturar valores léxicos sin transferir ownership del recurso capturado.

## Generics

<!-- @include: ../../.fragments/language/functions-generics/generics.md -->

Las funciones genéricas usan monomorfización nativa: el compilador emite una especialización LLVM por combinación concreta de tipos. La sustitución genérica funciona en arrays, referencias, opcionales y tipos de función.
