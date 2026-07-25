---
title: Objects and Interfaces
description: Interfaces, type aliases, optional and readonly fields, object updates, unions, and type utilities.
---

# Objects and Interfaces

tyrus uses TypeScript-style object syntax, but named interfaces and object aliases lower to native struct layouts.

## Interfaces

<!-- @include: ../.fragments/language/objects/interfaces.md -->

`readonly` prevents field reassignment. Optional fields read as `T?` and must be handled with narrowing or `??`. Object literals are checked for missing, extra and incorrectly typed fields. Object spread creates immutable updates with the same interface layout as the source object. When a field's value is a local variable with the same name, write the name once — `{ active }` is shorthand for `{ active: active }`, and mixes freely with explicit `key: value` fields and with a spread update.

## Field assignment

A field can be assigned in place with `object.field = value`, including compound forms such as `+=`, through nested receivers, and on indexed elements.

<!-- @include: ../.fragments/language/objects/field-assignment.md -->

In-place assignment requires a mutable binding: a `const` binding is deeply immutable, and a `readonly` field or a value of a `readonly` type rejects the write. In-place assignment currently works for number, boolean and char fields; to change a `string`, an array or a nested object field, build a new value with object spread.

## Interface Inheritance

An interface can `extend` one or more other interfaces to inherit their fields. The child interface requires every inherited field plus its own, so a value of the child type must provide all of them. Inheritance only merges fields — it does not make the child assignable to the parent (see the nominal layout below).

<!-- @include: ../.fragments/language/objects/interface-inheritance.md -->

## Nominal Native Layout

Unlike TypeScript, tyrus does not treat every matching object shape as interchangeable. Interfaces are native named product types, so passing a `CompleteUser` where `SummaryUser` is expected requires an explicit conversion object.

<!-- @include: ../.fragments/language/objects/nominal-native-layout.md -->

To hold values of several shapes in one collection, use a tagged union with a literal discriminant field and `match` instead of a shared base interface — it keeps every variant's fields and stays exhaustive:

<!-- @include: ../.fragments/language/objects/tagged-union-narrowing.md -->

## Type Aliases

<!-- @include: ../.fragments/language/objects/type-aliases.md -->

For object shapes, `type` and `interface` are equivalent in native layout. A `type` alias can also name unions, tuples, function types and utility types.

## Type Utilities

tyrus provides compile-time utilities such as `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` and `Extract<T, U>`.

<!-- @include: ../.fragments/language/objects/type-utilities.md -->

Type utilities compose to create precise types from existing definitions:

<!-- @include: ../.fragments/language/objects/type-utilities-composition.md -->

## Union Types

<!-- @include: ../.fragments/language/objects/union-types.md -->

Tagged unions narrow through literal discriminant checks. The compiler tracks positive and negative branches so each branch exposes the fields available for the narrowed variant set.

Unions also work with enums for type-safe event payloads:

<!-- @include: ../.fragments/language/objects/union-with-enums.md -->
