---
title: Colecciones
description: Arrays, tuplas, Record, Set, Map, métodos funcionales, ordenación, flattening y comportamiento nativo de colecciones.
---

# Colecciones

Colecciones en tyrus mantienen sintaxis familiar de TypeScript mientras usan layouts de memoria nativos y tipos estáticos.

## Arrays

<!-- @include: ../../.fragments/language/collections/arrays-overview.md -->

Both `T[]` and `Array<T>` are accepted. Indexed reads and writes perform runtime bounds checks. Mutating methods require a `let` receiver. `length` follows the TypeScript API, while `capacity` is a read-only tyrus extension exposing reserved native storage.

::: warning Mutating methods require `let`
A `const` array is deeply immutable. Calling `push`, `sort`, `reverse`, or other mutating methods on a `const` array is a compile error.
:::

<!-- @include: ../../.fragments/language/collections/const-mutate-error.md -->
<!-- @include: ../../.fragments/language/collections/error-code-frame.md -->

## Functional Methods

### map

<!-- @include: ../../.fragments/language/collections/functional-map.md -->

### filter

<!-- @include: ../../.fragments/language/collections/functional-filter.md -->

### reduce

<!-- @include: ../../.fragments/language/collections/functional-reduce.md -->

### reduceRight

<!-- @include: ../../.fragments/language/collections/functional-reduceRight.md -->

### find

<!-- @include: ../../.fragments/language/collections/functional-find.md -->

### findLast

<!-- @include: ../../.fragments/language/collections/functional-findLast.md -->

### findIndex

<!-- @include: ../../.fragments/language/collections/functional-findIndex.md -->

### findLastIndex

<!-- @include: ../../.fragments/language/collections/functional-findLastIndex.md -->

### some

<!-- @include: ../../.fragments/language/collections/functional-some.md -->

### every

<!-- @include: ../../.fragments/language/collections/functional-every.md -->

### forEach

<!-- @include: ../../.fragments/language/collections/functional-forEach.md -->

### flat

<!-- @include: ../../.fragments/language/collections/functional-flat.md -->

### flatMap

<!-- @include: ../../.fragments/language/collections/functional-flatMap.md -->

### sort

<!-- @include: ../../.fragments/language/collections/functional-sort.md -->

### toSorted

<!-- @include: ../../.fragments/language/collections/functional-toSorted.md -->

### toReversed

<!-- @include: ../../.fragments/language/collections/functional-toReversed.md -->

### reverse

<!-- @include: ../../.fragments/language/collections/functional-reverse.md -->

### slice

<!-- @include: ../../.fragments/language/collections/functional-slice.md -->

Indexar con un `Range` es azúcar para `.slice()`: `arr[a..b]` es `arr.slice(a, b)`, y toda forma abierta también funciona — `arr[a..]`, `arr[..b]`, `arr[..=b]` y el rango completo `arr[..]`. Igual que `.slice()`, esto siempre copia a un array nuevo; los arrays de tyrus todavía no tienen representación de slice prestado sin copia.

<!-- @include: ../../.fragments/language/collections/range-slicing.md -->

### splitAt

<!-- @include: ../../.fragments/language/collections/functional-splitAt.md -->

`splitAt` siempre devuelve dos arrays comunes de tamaño dinámico (`[T[], T[]]`), nunca un par de tamaño fijo `[T; N]` — tyrus no tiene ese tipo. `index` puede ser igual a la longitud del array, produciendo una segunda mitad vacía, pero un índice mayor es un error de compilación cuando la longitud del array se conoce estáticamente, y un abort en tiempo de ejecución en caso contrario.

### count

<!-- @include: ../../.fragments/language/collections/functional-count.md -->

`count()` devuelve la longitud; `count(valor)` cuenta elementos iguales a `valor`; `count(condición)` — una expresión común que referencia exactamente un identificador todavía no declarado en el ámbito actual — se convierte en una condición implícita por elemento, azúcar para `count((implicitParam): boolean => condición)` sin necesidad de escribir ninguna arrow function. Un identificador que ya resuelve en el ámbito no es libre, así que la expresión se comprueba como una llamada común `count(valor)` — comparar su resultado (constante) `boolean` contra el tipo del elemento es un error de compilación que cita el identificador que ensombreció el parámetro implícito. Una expresión que referencia más de un identificador no declarado también es un error de compilación, ya que el azúcar solo introduce un parámetro implícito.

### concat

<!-- @include: ../../.fragments/language/collections/functional-concat.md -->

### join

<!-- @include: ../../.fragments/language/collections/functional-join.md -->

### includes

<!-- @include: ../../.fragments/language/collections/functional-includes.md -->

### indexOf

<!-- @include: ../../.fragments/language/collections/functional-indexOf.md -->

### lastIndexOf

<!-- @include: ../../.fragments/language/collections/functional-lastIndexOf.md -->

### splice

<!-- @include: ../../.fragments/language/collections/functional-splice.md -->

`splice(start, deleteCount?, ...items)` modifica el receptor y devuelve un nuevo array con los elementos eliminados. Los índices iniciales negativos cuentan desde el final, la eliminación se limita al intervalo disponible y los valores insertados deben coincidir con el tipo de los elementos del array.

### fill

<!-- @include: ../../.fragments/language/collections/functional-fill.md -->

### copyWithin

<!-- @include: ../../.fragments/language/collections/functional-copyWithin.md -->

### at

<!-- @include: ../../.fragments/language/collections/functional-at.md -->

### keys

<!-- @include: ../../.fragments/language/collections/functional-keys.md -->

### values

<!-- @include: ../../.fragments/language/collections/functional-values.md -->

### entries

<!-- @include: ../../.fragments/language/collections/functional-entries.md -->

### with

<!-- @include: ../../.fragments/language/collections/functional-with.md -->

### Chaining

Functional methods chain into readable data pipelines:

<!-- @include: ../../.fragments/language/collections/functional-chaining.md -->

## Tuples

<!-- @include: ../../.fragments/language/collections/tuples.md -->

Tuples lower to native structs, not JavaScript arrays. Tuple indexes must be integer literals, so out-of-range access is a compile error.

Un wildcard `_` en una posición de desestructuración descarta ese elemento: igual se extrae y se libera como cualquier otra variable local, pero no declara ningún nombre que el resto del ámbito pueda volver a leer, así que un `_` posterior en el mismo patrón nunca choca con uno anterior. Leer `_` después es un error común de identificador no declarado, igual que cualquier otro nombre nunca declarado.

## Record, Set, and Map

### Record

<!-- @include: ../../.fragments/language/collections/record.md -->

### Set

<!-- @include: ../../.fragments/language/collections/set.md -->

### Map

<!-- @include: ../../.fragments/language/collections/map.md -->
