---
title: Async y Await
description: Status actual a nivel de lenguaje de funciones async, expresiones await y Promise<T> en rsts.
---

# Async y Await

rsts soporta parsing y type checking para `async`, `await` y `Promise<T>`.

## Status

- `async function f(): Promise<T>` es aceptado por el parser y el checker.
- `await value` exige que `value` sea `Promise<T>` y produce `T`.
- `Promise` está reservado para el tipo nativo de resultado async; imports, aliases o declaraciones de usuario llamadas `Promise` se rechazan con `promise-native-shadow`.
- El Language Server ofrece Quick Fixes para `return await` redundante y para agregar `async` a la función non-async que contiene `await` cuando la edición es determinística.
- El Language Server muestra hover nativo para `Promise<T>` y completions planeadas para métodos estáticos y de instancia de Promise.
- La generación de código admite funciones async nombradas que retornan `Promise<void>` con parámetros obligatorios que utilizan tipos de valor compatibles.
- Una `async function main(): Promise<void>` sin parámetros puede suspenderse y reanudarse en múltiples expresiones `await` de nivel superior, con instrucciones comunes antes, entre y después de ellas.
- Los bindings locales con tipos de valor compatibles, incluidos números y booleanos, pueden atravesar suspensiones posteriores y conservar asignaciones. Los literales string inmutables también pueden atravesar suspensiones.
- Strings dinámicas, arrays, objetos y otros valores locales con ownership anteriores a una suspensión posterior aún no son compatibles y producen un error explícito.
- Las funciones async con parámetros, payloads de Promise distintos de void, puntos de suspensión anidados, closures async y retornos async explícitos con valor todavía producen errores de generación de código no soportado.

## Ejemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Status de Runtime

Async y await continúan experimentales en v0.1.0. El subconjunto ejecutable está limitado actualmente a funciones `Promise<void>` con parámetros obligatorios de tipos de valor, puntos de suspensión de nivel superior en `async main` sin parámetros, locals con tipos de valor compatibles y literales string inmutables conservados a través de esas suspensiones.
