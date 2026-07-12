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
- El Language Server muestra hover nativo para `Promise<T>` y completions planeadas para métodos estáticos y de instancia de Promise al estilo JavaScript.
- El codegen ejecuta el primer recorte nativo: una `async function main(): Promise<void>` sin parámetros, `await` ni `return` explícito se transforma en un frame pollable y se ejecuta mediante el executor Tokio interno.
- Otras funciones async, retornos async explícitos y el lowering de `await` todavía producen errores explícitos de codegen no soportado, sin ejecutarse silenciosamente de forma síncrona.

## Ejemplo

<!-- @include: ../../.fragments/language/async-await/async-main.md -->

## Status de Runtime

Async y await continúan experimentales en v0.1.0. El runtime ahora tiene promises thread-safe, infraestructura de suspensión dirigida por wake y un executor Tokio, pero solo el subconjunto de `async main` anterior es ejecutable. El código de producción no debe asumir que las funciones async generales o `await` funcionan hasta completar sus respectivas fases de lowering.
