---
title: Pattern Matching
description: Expresiones match, arms con guard, wildcard, narrowing de unions y exhaustividad.
---

# Pattern Matching

`match` es una forma nativa de flujo de control de tyrus. Es intencionalmente diferente de TypeScript, que no tiene sintaxis nativa de pattern matching.

Los arms usan directamente `pattern => body`. Para una única expresión devuelta, usa la forma compacta `pattern => expression;`; el punto y coma es obligatorio. Los arms con bloque siguen siendo compatibles y su punto y coma final es opcional. Los paréntesis alrededor de un patrón son opcionales para todos los patrones soportados, por lo que `"ready" =>` y `("ready") =>` son equivalentes.

```tyrus
function label(score: i32): string {
    match (score) {
        90..=100 => "A";
        _ => { return "F" }
    }
}
```

## Match en Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Los patrones soportados incluyen matches de literal, wildcard `_`, bindings de captura, arms con guard y destructuring de objeto con match de campo literal. Los patrones de array se parsean, pero actualmente se rechazan hasta que array-pattern codegen sea implementado.

## Match de Literal

Compara directamente contra valores constantes como strings, números o booleanos.

<!-- @include: ../../.fragments/language/pattern-matching/literal-match.md -->

## Patrones de Range

Compara un valor numérico o `char` contra un intervalo acotado: `a..b` excluye `b`, `a..=b` lo incluye, y cualquiera de los límites puede omitirse para un range abierto (`..b`, `a..`). Un límite del range debe ser asignable al propio tipo del sujeto — comparar un `string` contra un range numérico es un error de compilación.

<!-- @include: ../../.fragments/language/pattern-matching/range-pattern.md -->

Un range vacío o invertido (`10..5`) es un warning, no un error — simplemente nunca coincide, igual que cualquier otro arm inalcanzable. Detectar arms superpuestos y verificar la exhaustividad para un tipo numérico finito (`u8`, por ejemplo) son decisiones deliberadas de alcance, no vacíos: ambos siguen abiertos, como refinamientos rastreados, no comportamiento obligatorio.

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
