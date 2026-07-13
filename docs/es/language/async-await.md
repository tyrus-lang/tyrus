---
title: Async y Await
description: Status actual a nivel de lenguaje de funciones async, expresiones await y Promise<T> en rsts.
---

# Async y Await

rsts ofrece funciones `async` ejecutables, expresiones `await`, valores nativos `Promise<T>` y manejo estructurado de rechazos.

## Status

- `async function f(): Promise<T>` es aceptado por el parser y el checker.
- `await value` exige que `value` sea `Promise<T>` y produce `T`.
- `Promise` está reservado para el tipo nativo de resultado async; imports, aliases o declaraciones de usuario llamadas `Promise` se rechazan con `promise-native-shadow`.
- El Language Server ofrece Quick Fixes para `return await` redundante y para agregar `async` a la función non-async que contiene `await` cuando la edición es determinística.
- `Error` es el motivo público estable de rechazo y expone una `message` readonly; el checker rechaza valores arbitrarios como motivos.
- `AggregateError` expone una `message` estable y una lista ordenada readonly `errors: Error[]` para fallos agregados.
- `try`/`catch`/`finally` async maneja awaits rechazados y ejecuta `finally` una vez en los caminos compatibles.
- El Language Server muestra hover, completion y metadatos de signature para `Promise<T>`, `Error`, `AggregateError`, combinadores de Promise y continuaciones programadas.
- La generación de código admite funciones async nombradas que retornan `Promise<void>` o `Promise<T>` cuando `T` es un tipo de valor compatible, incluidos retornos explícitos con valor y delegación con `return await`.
- Una `async function main(): Promise<void>` sin parámetros puede suspenderse y reanudarse en múltiples expresiones `await` de nivel superior, con instrucciones comunes antes, entre y después de ellas.
- Los bindings locales con tipos de valor compatibles, incluidos números y booleanos, pueden atravesar suspensiones posteriores y conservar asignaciones. Los literales string inmutables también pueden atravesar suspensiones.
- Los payloads de Promise se transfieren una sola vez mediante `await`; las strings y arrays con ownership compatibles tienen cleanup de runtime cuando se descartan sin consumo.
- Una Promise no puede descartarse como expresión aislada: `async-unused-promise` exige que el llamador espere, retorne o conserve la Promise para un `await` posterior explícito, evitando que el trabajo async sobreviva silenciosamente al límite del programa.
- Los locals dinámicos con ownership que deben permanecer vivos durante una suspensión, los puntos de suspensión anidados y algunas closures async todavía producen errores explícitos de generación de código no soportado.

## Fundamentos de Promise <Badge type="tip" text="Completada" />

- [x] Los rechazos y cancelaciones se propagan mediante `await`.
- [x] `try`/`catch`/`finally` async conserva el error y ejecuta `finally` una vez.
- [x] `Error` nativo y `AggregateError` ordenado proporcionan motivos estables de rechazo.
- [x] Los payloads con ownership se transfieren una vez, y los payloads compatibles descartados reciben cleanup profundo.
- [x] Los arrays de payloads agregados conservan ownership sin copia superficial ni double-free.
- [x] Las entradas perdedoras de `race` y `any` permanecen retenidas de forma segura hasta su liquidación.
- [x] `all`, `allSettled`, `any` y `race` tienen reglas deterministas de ordenación.
- [x] Los thenables externos se rechazan con un diagnóstico estable.
- [x] Los callbacks de continuación se programan y nunca se ejecutan inline durante la liquidación.
- [x] Las continuaciones aplanan las Promises retornadas.
- [x] Las operaciones agregadas validan límites y overflow de asignación antes de reservar memoria.
- [x] Las pruebas de runtime cubren liquidación, rechazo, concurrencia, waiters, orden, cleanup, entradas vacías, descarte anticipado y ausencia de busy-wait.
- [x] El Language Server expone tipos compartidos, hover, completion, signature help, diagnósticos y Quick Fixes aplicables.
- [x] README, documentación localizada y ejemplo ejecutable están sincronizados.

## Ejemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Status de Runtime

Async y await continúan experimentales en v0.1.0. La liquidación de Promises está dirigida por callbacks, sin busy-wait. Las operaciones agregadas conservan el orden de entrada, retienen las entradas perdedoras hasta su liquidación, aplican límites de asignación verificados y usan la primera liquidación observada en carreras. Los callbacks de continuación se programan en lugar de ejecutarse inline, y las Promises retornadas se aplanan. La superficie pública completa de métodos sigue condicionada a la fase de la biblioteca Promise, aunque estas bases de runtime y signatures del editor ya están disponibles.
