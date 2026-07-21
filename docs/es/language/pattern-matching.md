---
title: Pattern Matching
description: Expresiones match, arms con guard, wildcard, narrowing de unions y exhaustividad.
---

# Pattern Matching

`match` es una forma nativa de flujo de control de tyrus. Es intencionalmente diferente de TypeScript, que no tiene sintaxis nativa de pattern matching.

Los arms usan directamente `pattern => body`. Los paréntesis alrededor de un patrón son opcionales para todos los patrones soportados, por lo que `"ready" =>` y `("ready") =>` son equivalentes. `when` no tiene sintaxis activa, pero permanece reservado y no puede usarse como identificador.

## Match en Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Los patrones soportados incluyen matches de literal, wildcard `_`, bindings de captura, arms con guard y destructuring de objeto con match de campo literal. Los patrones de array se parsean, pero actualmente se rechazan hasta que array-pattern codegen sea implementado.

## Match de Literal

Compara directamente contra valores constantes como strings, números o booleanos.

<!-- @include: ../../.fragments/language/pattern-matching/literal-match.md -->

## Patrones de Binding

Captura valores coincidentes en variables para usar en el cuerpo del arm.

<!-- @include: ../../.fragments/language/pattern-matching/binding-pattern.md -->

## Patrón Wildcard

Usa `_` para coincidir con cualquier valor que no fue coincidido por arms anteriores.

<!-- @include: ../../.fragments/language/pattern-matching/wildcard-pattern.md -->

## Arms con Guard

Agrega condiciones `if` en arms para coincidencia más específica.

<!-- @include: ../../.fragments/language/pattern-matching/guard-pattern.md -->

## Destructuring de Objeto

Desestructura objetos y coincide con valores específicos de campos.

<!-- @include: ../../.fragments/language/pattern-matching/object-destructure.md -->

## Patrones Combinados

Combina narrowing de tipo, guards y match de literal para lógica compleja.

<!-- @include: ../../.fragments/language/pattern-matching/combined-patterns.md -->

## Exhaustividad

Para subjects cerrados como enum, boolean, literal union y tagged union, `match` debe cubrir toda variante o incluir `_`. Arms inalcanzables se reportan como warnings.

::: tip Switch tiene una página dedicada
Usa [`switch`](./switch.md) para dispatch literal sobre valores primitivos. Usa `match` cuando importan destructuring, narrowing o exhaustividad.
:::
