---
title: Objetos e Interfaces
description: Interfaces, type aliases, campos opcionais e readonly, updates de objeto, unions e type utilities.
---

# Objetos e Interfaces

tyrus usa sintaxe de objeto no estilo TypeScript, mas interfaces nomeadas e aliases de objeto fazem lowering para layouts de struct nativos.

## Interfaces

<!-- @include: ../../.fragments/language/objects/interfaces.md -->

`readonly` impede reatribuição do campo. Campos opcionais leem como `T?` e devem ser tratados com narrowing ou `??`. Literais de objeto são checados para campos ausentes, extras e com tipo incorreto. Object spread cria updates imutáveis com o mesmo layout de interface do objeto de origem. Quando o valor de um campo é uma variável local com o mesmo nome, escreva o nome uma única vez — `{ active }` é açúcar sintático para `{ active: active }`, e combina livremente com campos explícitos `key: value` e com um spread update.

## Atribuição de campo

Um campo pode ser atribuído no lugar com `object.field = value`, incluindo as formas compostas como `+=`, através de receptores aninhados e em elementos indexados.

<!-- @include: ../../.fragments/language/objects/field-assignment.md -->

A atribuição no lugar exige um binding mutável: um binding `const` é profundamente imutável, e um campo `readonly` ou um valor de um tipo `readonly` rejeita a escrita. A atribuição no lugar hoje funciona para campos de número, booleano e char; para trocar um campo `string`, um array ou um objeto aninhado, construa um novo valor com object spread.

## Herança de Interface

Uma interface pode `extend` uma ou mais outras interfaces para herdar seus campos. A interface filha exige todos os campos herdados mais os próprios, então um valor do tipo filho precisa fornecer todos eles. A herança só faz merge de campos — ela não torna a filha atribuível à pai (veja o layout nominal abaixo).

<!-- @include: ../../.fragments/language/objects/interface-inheritance.md -->

## Layout Nativo Nominal

Diferente de TypeScript, tyrus não trata todo formato de objeto compatível como intercambiável. Interfaces são tipos produto nativos nomeados, então passar um `CompleteUser` onde `SummaryUser` é esperado exige um objeto de conversão explícito.

<!-- @include: ../../.fragments/language/objects/nominal-native-layout.md -->

Para guardar valores de várias formas numa mesma coleção, use uma tagged union com um campo discriminante literal e `match` em vez de uma interface base compartilhada — ela preserva os campos de cada variante e mantém a exaustividade:

<!-- @include: ../../.fragments/language/objects/tagged-union-narrowing.md -->

## Type Aliases

<!-- @include: ../../.fragments/language/objects/type-aliases.md -->

Para formatos de objeto, `type` e `interface` são equivalentes no layout nativo. Um alias `type` também pode nomear unions, tuplas, tipos de função e utility types.

## Type Utilities

tyrus fornece utilities em tempo de compilação como `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` e `Extract<T, U>`.

<!-- @include: ../../.fragments/language/objects/type-utilities.md -->

Type utilities se compõem para criar tipos precisos a partir de definições existentes:

<!-- @include: ../../.fragments/language/objects/type-utilities-composition.md -->

## Union Types

<!-- @include: ../../.fragments/language/objects/union-types.md -->

Tagged unions fazem narrowing por checagens de discriminante literal. O compilador rastreia branches positivos e negativos para que cada branch exponha os campos disponíveis no conjunto de variantes narrow.

Unions também funcionam com enums para payloads de eventos tipados:

<!-- @include: ../../.fragments/language/objects/union-with-enums.md -->