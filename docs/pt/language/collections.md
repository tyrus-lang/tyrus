---
title: Coleções
description: Arrays, tuplas, Record, Set, Map, métodos funcionais, ordenação, flattening e comportamento nativo de coleções.
---

# Coleções

Coleções em tyrus mantêm sintaxe familiar do TypeScript enquanto usam layouts de memória nativos e tipos estáticos.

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

Indexar com um `Range` é açúcar para `.slice()`: `arr[a..b]` é `arr.slice(a, b)`, e toda forma aberta também funciona — `arr[a..]`, `arr[..b]`, `arr[..=b]` e o range completo `arr[..]`. Assim como `.slice()`, isso sempre copia para um array novo; arrays de tyrus ainda não têm representação de fatia emprestada sem cópia.

<!-- @include: ../../.fragments/language/collections/range-slicing.md -->

### splitAt

<!-- @include: ../../.fragments/language/collections/functional-splitAt.md -->

`splitAt` sempre retorna dois arrays comuns de tamanho dinâmico (`[T[], T[]]`), nunca um par de tamanho fixo `[T; N]` — tyrus não tem esse tipo. `index` pode ser igual ao comprimento do array, produzindo uma segunda metade vazia, mas um índice maior é erro de compilação quando o comprimento do array é conhecido estaticamente, e abort em tempo de execução caso contrário.

### count

<!-- @include: ../../.fragments/language/collections/functional-count.md -->

`count()` retorna o comprimento; `count(valor)` conta elementos iguais a `valor`; `count(condição)` — uma expressão comum referenciando exatamente um identificador ainda não declarado no escopo atual — vira uma condição implícita por elemento, açúcar para `count((implicitParam): boolean => condição)` sem precisar escrever nenhuma arrow function. Um identificador que já resolve no escopo não é livre, então a expressão é checada como uma chamada comum `count(valor)` — comparar seu resultado (constante) `boolean` contra o tipo do elemento é erro de compilação citando o identificador que sombreou o parâmetro implícito. Uma expressão referenciando mais de um identificador não declarado também é erro de compilação, já que o açúcar só introduz um parâmetro implícito.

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

`splice(start, deleteCount?, ...items)` modifica o receptor e retorna um novo array com os elementos removidos. Índices iniciais negativos contam a partir do fim, a remoção é limitada ao intervalo disponível e os valores inseridos devem corresponder ao tipo dos elementos do array.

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

Um wildcard `_` numa posição de desestruturação descarta aquele elemento: ele ainda é extraído e liberado como qualquer outro local, mas não declara nenhum nome que o resto do escopo possa ler de volta, então um `_` posterior no mesmo padrão nunca colide com um anterior. Ler `_` depois disso é um erro comum de identificador não declarado, igual a qualquer outro nome nunca declarado.

## Record, Set, and Map

### Record

<!-- @include: ../../.fragments/language/collections/record.md -->

### Set

<!-- @include: ../../.fragments/language/collections/set.md -->

### Map

<!-- @include: ../../.fragments/language/collections/map.md -->
