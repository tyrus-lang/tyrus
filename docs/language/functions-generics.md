---
title: Functions, Closures, and Generics
description: Arrow functions, function values, closures, generic functions, constraints, and monomorphization.
---

# Functions, Closures, and Generics

tyrus uses TypeScript-style arrow functions and native function values.

## Functions

<!-- @include: ../.fragments/language/functions-generics/functions.md -->

Function signatures include parameter and return types. Expression bodies return implicitly. A non-`void` function must return a value on every reachable path.

## Function Values

<!-- @include: ../.fragments/language/functions-generics/function-values.md -->

Function values can be stored and called. They may capture lexical values, subject to ownership and lifetime rules.

A named function is itself a first-class value: it can be passed as an argument, aliased to another binding, and used as an array callback. A top-level `const name = (…) => …` declares a named function, so the same applies to it.

<!-- @include: ../.fragments/language/functions-generics/function-values-passing.md -->

A function can also return a function. The returned value keeps its function type, so a binding that receives it stays callable without an annotation.

<!-- @include: ../.fragments/language/functions-generics/make-adder.md -->

The returned function can also be called directly, without a binding in between. The callee is then an expression rather than a name, so it carries no signature to look up: its type is the whole contract, and calling something that is not a function value is `E0618` with the range on the callee.

<!-- @include: ../.fragments/language/functions-generics/immediate-call.md -->

::: warning Capture across two levels is not supported yet
A closure that captures a binding from two levels out, as in `(a) => (b) => (c) => a + b + c`, is rejected by closure conversion. `tyrus check` currently accepts it and code generation then fails, so the failure surfaces at build time rather than during checking.
:::


## Mutable Parameters

<!-- @include: ../.fragments/language/functions-generics/mutable-parameters.md -->

`mut` allows reassignment inside the function body without making the caller binding mutable.

## Rest Parameters

<!-- @include: ../.fragments/language/functions-generics/rest-parameters.md -->

A rest parameter (`...name: T[]`) must be the last parameter and collects the trailing arguments into an array. It accepts individual arguments, a `...spread` of an existing array, no arguments at all, and any combination alongside leading fixed parameters. Individual arguments are checked against the element type; a spread argument is checked against the whole array type.

## Closures

<!-- @include: ../.fragments/language/functions-generics/closures.md -->

Function values use a native closure representation with a function pointer and an environment pointer. Synchronous functional-array callbacks can capture lexical values without transferring ownership of the captured resource.

## Generics

<!-- @include: ../.fragments/language/functions-generics/generics.md -->

Generic functions use native monomorphization: the compiler emits one LLVM specialization per concrete type combination. Generic substitution works through arrays, references, optionals and function types.
