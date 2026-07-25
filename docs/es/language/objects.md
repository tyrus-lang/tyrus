---
title: Objetos e Interfaces
description: Interfaces, type aliases, campos opcionales y readonly, updates de objeto, unions y type utilities.
---

# Objetos e Interfaces

tyrus usa sintaxis de objeto estilo TypeScript, pero interfaces nombradas y aliases de objeto hacen lowering a layouts de struct nativos.

## Interfaces

<!-- @include: ../../.fragments/language/objects/interfaces.md -->

`readonly` impide reasignar el campo. Los campos opcionales se leen como `T?` y deben tratarse con narrowing o `??`. Los literales de objeto se comprueban para campos ausentes, extra y con tipo incorrecto. Object spread crea updates inmutables con el mismo layout de interface del objeto fuente. Cuando el valor de un campo es una variable local con el mismo nombre, escribe el nombre una sola vez — `{ active }` es azúcar sintáctico para `{ active: active }`, y se combina libremente con campos explícitos `key: value` y con un spread update.

## Asignación de campo

Un campo puede asignarse en el lugar con `object.field = value`, incluidas las formas compuestas como `+=`, a través de receptores anidados y en elementos indexados.

<!-- @include: ../../.fragments/language/objects/field-assignment.md -->

La asignación en el lugar exige un binding mutable: un binding `const` es profundamente inmutable, y un campo `readonly` o un valor de un tipo `readonly` rechaza la escritura. La asignación en el lugar hoy funciona para campos de número, booleano y char; para cambiar un campo `string`, un array o un objeto anidado, construye un nuevo valor con object spread.

## Herencia de Interface

Una interface puede `extend` una o más interfaces para heredar sus campos. La interface hija exige todos los campos heredados más los propios, así que un valor del tipo hijo debe proporcionarlos todos. La herencia solo hace merge de campos — no hace que la hija sea asignable a la padre (ver el layout nominal abajo).

<!-- @include: ../../.fragments/language/objects/interface-inheritance.md -->

## Layout Nativo Nominal

A diferencia de TypeScript, tyrus no trata toda forma de objeto compatible como intercambiable. Las interfaces son tipos producto nativos nombrados, así que pasar un `CompleteUser` donde se espera `SummaryUser` exige un objeto de conversión explícito.

<!-- @include: ../../.fragments/language/objects/nominal-native-layout.md -->

Para guardar valores de varias formas en una misma colección, usa una tagged union con un campo discriminante literal y `match` en lugar de una interface base compartida — conserva los campos de cada variante y mantiene la exhaustividad:

<!-- @include: ../../.fragments/language/objects/tagged-union-narrowing.md -->

## Type Aliases

<!-- @include: ../../.fragments/language/objects/type-aliases.md -->

Para formas de objeto, `type` e `interface` son equivalentes en layout nativo. Un alias `type` también puede nombrar unions, tuplas, tipos de función y utility types.

## Type Utilities

tyrus proporciona utilities en tiempo de compilación como `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` y `Extract<T, U>`.

<!-- @include: ../../.fragments/language/objects/type-utilities.md -->

Los type utilities componen para crear tipos precisos a partir de definiciones existentes:

<!-- @include: ../../.fragments/language/objects/type-utilities-composition.md -->

## Union Types

<!-- @include: ../../.fragments/language/objects/union-types.md -->

Tagged unions hacen narrowing mediante comprobaciones de discriminante literal. El compilador rastrea branches positivos y negativos para que cada branch exponga los campos disponibles del conjunto de variantes narrowed.

Las unions también funcionan con enums para payloads de eventos tipados:

<!-- @include: ../../.fragments/language/objects/union-with-enums.md -->
