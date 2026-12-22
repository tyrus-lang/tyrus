---
title: Pattern Matching
description: Expresiones match, arms con guard, wildcard, narrowing de unions y exhaustividad.
---

# Pattern Matching

`match` es una forma nativa de flujo de control de tyrus. El checker garantiza que todos los patrones estén cubiertos o exista un caso predeterminado.

Los arms usan directamente `pattern => body`. Para una única expresión devuelta, usa la forma compacta `pattern => expression;`; el punto y coma es obligatorio. Los arms con bloque siguen siendo compatibles y su punto y coma final es opcional. Los paréntesis alrededor de un patrón son opcionales para todos los patrones soportados, por lo que `"ready" =>` y `("ready") =>` son equivalentes.

<!-- @include: ../../.fragments/language/pattern-matching/pattern-matching.md -->

::: warning Un arm compacto es un `return`
`pattern => expression;` devuelve `expression` desde la función que lo contiene, exactamente como `return expression;`. Por eso, dentro de un bucle, sale de la función entera, no solo del bucle, y nada después del `match` se ejecuta. El programa de abajo imprime solo `one`. Para ejecutar el arm y continuar, usa un arm con bloque, `1 => { print("one"); }`.

<!-- @include: ../../.fragments/language/pattern-matching/compact-arm-returns.md -->
:::

## Match como valor

Un `match` puede ser el inicializador de un `const` o de un `let`. En ese caso los brazos se separan con `,`, y `patrón => valor` entrega el valor a la declaración en lugar de devolverlo. Los paréntesis alrededor del valor examinado son opcionales en esta forma.

<!-- @include: ../../.fragments/language/pattern-matching/match-value.md -->

Cada brazo entrega un valor o sale: un brazo escrito como bloque termina con `return`, `throw` o `continue`. Algún brazo siempre tiene que coincidir, así que un valor con más casos que los que nombran los brazos necesita un `_` final. Sin anotación, el primer brazo que entrega un valor define el tipo, y los demás se verifican contra él.

Un brazo que no hace ninguna de las dos cosas se rechaza, porque la declaración quedaría sin valor allí:

::: danger error
<!-- @include: ../../.fragments/language/pattern-matching/match-value-error.md -->
:::

`match` solo entrega un valor a una declaración. Para usarlo como argumento o como parte de una expresión, declare el valor antes.

## Match en Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Los patrones soportados incluyen matches de literal, wildcard `_`, bindings de captura, arms con guard, destructuring de objeto con match de campo literal y patrones de array.

## Patrones Alternativos

Separa alternativas con `|` para compartir un arm entre patrones literales, de rango, estructurales o de variantes unitarias. Por ahora, las alternativas no pueden declarar bindings; el checker emite `E0658` cuando alguna declara uno.

<!-- @include: ../../.fragments/language/pattern-matching/or-patterns.md -->

## Patrones de Array

Los patrones de array desestructuran valores `Array<T>` y `readonly Array<T>`. `[]` coincide solo con un array vacío, `[first, second]` coincide exactamente con dos elementos y `[head, ...tail]` coincide con uno o más elementos. Los bindings de elementos tienen tipo `T`; `tail` es un nuevo `Array<T>` con propiedad de los elementos restantes, equivalente a `values.slice(1)`, y no una vista prestada. Un patrón de array permite como máximo un patrón de resto, debe ser final y debe ser un binding o `_`. Los elementos literales deben ser asignables a `T`. Los patrones de array anidados y la exhaustividad por longitud aún no están disponibles porque los arrays ordinarios no llevan la longitud en el tipo.

<!-- @include: ../../.fragments/language/pattern-matching/array-patterns.md -->

## Match de Literal

Compara directamente contra valores constantes como strings, números o booleanos.

Un literal tiene que ser un valor que el subject pueda tener: un subject de punto flotante se compara con `2.0`, y no con `2`, y un número que no cabe en el tipo del subject se rechaza. Los números pueden ser negativos. Cuando el subject es una unión o un opcional, el literal coincide solo con el miembro de su propio tipo, y un literal nunca cuenta como cobertura del tipo entero.

<!-- @include: ../../.fragments/language/pattern-matching/literal-match.md -->

## Patrones de Range

Compara un valor numérico o `char` contra un intervalo acotado: `a..b` excluye `b`, `a..=b` lo incluye, y cualquiera de los límites puede omitirse para un range abierto (`..b`, `a..`). Un límite del range debe ser asignable al propio tipo del sujeto, comparar un `string` contra un range numérico es un error de compilación.

<!-- @include: ../../.fragments/language/pattern-matching/range-pattern.md -->

Un range vacío o invertido (`10..5`) es un warning, no un error, simplemente nunca coincide, igual que cualquier otro arm inalcanzable. Detectar arms superpuestos y verificar la exhaustividad para un tipo numérico finito (`u8`, por ejemplo) son decisiones deliberadas de alcance, no vacíos: ambos siguen abiertos, como refinamientos rastreados, no comportamiento obligatorio.

## Patrones de Binding

Captura valores coincidentes en variables para usar en el cuerpo del arm.

<!-- @include: ../../.fragments/language/pattern-matching/binding-pattern.md -->

## Patrón Wildcard

Usa `_` para coincidir con cualquier valor que no fue coincidido por arms anteriores.

<!-- @include: ../../.fragments/language/pattern-matching/wildcard-pattern.md -->

## Arms con Guard

Agrega condiciones `if` en arms para coincidencia más específica.

El guard de un arm solo se ejecuta cuando el patrón de ese arm coincide, así que puede leer los bindings.

<!-- @include: ../../.fragments/language/pattern-matching/guard-pattern.md -->

## Destructuring de Objeto

Desestructura objetos y coincide con valores específicos de campos.

Un patrón nombra los campos que necesita y puede dejar fuera los demás. Un campo opcional conserva el tipo `T?` en el binding. Un patrón sin literales coincide con todo valor de una interfaz, así que puede ser el último arm. Sobre una unión, el patrón tiene que describir exactamente un miembro: compara el campo que diferencia a los miembros, como en `{ kind: "circle", radius }`.

<!-- @include: ../../.fragments/language/pattern-matching/object-destructure.md -->

## Patrones Combinados

Combina narrowing de tipo, guards y match de literal para lógica compleja.

<!-- @include: ../../.fragments/language/pattern-matching/combined-patterns.md -->

## Patrones de Variante de Enum

Haz match de un enum algebraico por variante y liga un nombre por cada campo del payload. Una variante con dos campos exige dos bindings: un único nombre para un payload de varios campos se rechaza, porque no hay forma de leer los campos de vuelta a partir de él. Una variante sin payload no acepta ningún binding.

<!-- @include: ../../.fragments/language/pattern-matching/enum-variant-pattern.md -->

## Exhaustividad

Para subjects cerrados como enum, boolean, literal union y tagged union, `match` debe cubrir toda variante o incluir `_`. Arms inalcanzables se reportan como warnings.

::: tip Switch está documentado en Flujo de control
Usa [`switch`](./control-flow.md#switch-y-match) para dispatch literal sobre valores primitivos. Usa `match` cuando importan destructuring, narrowing o exhaustividad.
:::
