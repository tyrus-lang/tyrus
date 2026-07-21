---
title: Pattern Matching
description: Expressões match, arms com guard, wildcard, narrowing de unions e exaustividade.
---

# Pattern Matching

`match` é uma forma nativa de fluxo de controle do tyrus. Ela é intencionalmente diferente de TypeScript, que não tem sintaxe nativa de pattern matching.

Arms usam diretamente `pattern => body`. Parênteses ao redor de um padrão são opcionais para todos os padrões suportados, portanto `"ready" =>` e `("ready") =>` são equivalentes. `when` não tem sintaxe ativa, mas permanece reservado e não pode ser usado como identificador.

## Match em Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Padrões suportados incluem matches de literal, wildcard `_`, bindings de captura, arms com guard e destructuring de objeto com match de campo literal. Padrões de array são parseados, mas atualmente rejeitados até que array-pattern codegen seja implementado.

## Match de Literal

Compare diretamente contra valores constantes como strings, números ou booleanos.

<!-- @include: ../../.fragments/language/pattern-matching/literal-match.md -->

## Padrões de Binding

Capture valores correspondidos em variáveis para usar no corpo da arm.

<!-- @include: ../../.fragments/language/pattern-matching/binding-pattern.md -->

## Padrão Wildcard

Use `_` para corresponder a qualquer valor que não foi correspondido por arms anteriores.

<!-- @include: ../../.fragments/language/pattern-matching/wildcard-pattern.md -->

## Arms com Guard

Adicione condições `if` em arms para correspondência mais específica.

<!-- @include: ../../.fragments/language/pattern-matching/guard-pattern.md -->

## Destructuring de Objeto

Desestruture objetos e corresponda a valores específicos de campos.

<!-- @include: ../../.fragments/language/pattern-matching/object-destructure.md -->

## Padrões Combinados

Combine narrowing de tipo, guards e match de literal para lógica complexa.

<!-- @include: ../../.fragments/language/pattern-matching/combined-patterns.md -->

## Exaustividade

Para subjects fechados como enum, boolean, literal union e tagged union, `match` deve cobrir toda variante ou incluir `_`. Arms inalcançáveis são reportados como warnings.

::: tip Switch tem uma página dedicada
Use [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Use `match` quando destructuring, narrowing ou exaustividade importam.
:::
