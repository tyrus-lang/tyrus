---
title: Pattern Matching
description: Expressões match, arms com guard, wildcard, narrowing de unions e exaustividade.
---

# Pattern Matching

`match` é uma forma nativa de fluxo de controle do tyrus. Ela é intencionalmente diferente de TypeScript, que não tem sintaxe nativa de pattern matching.

## Match em Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Padrões suportados incluem matches de literal, wildcard `_`, bindings de captura, arms com guard e destructuring de objeto com match de campo literal. Padrões de array são parseados, mas atualmente rejeitados até que array-pattern codegen seja implementado.

## Exaustividade

Para subjects fechados como enum, boolean, literal union e tagged union, `match` deve cobrir toda variante ou incluir `_`. Arms inalcançáveis são reportados como warnings.

::: tip Switch tem uma página dedicada
Use [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Use `match` quando destructuring, narrowing ou exaustividade importam.
:::