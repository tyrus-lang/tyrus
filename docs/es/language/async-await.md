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
- Code generation actualmente rechaza construcciones async con un diagnóstico explícito hasta que el lowering async y la ejecución en runtime estén implementados.

## Ejemplo

```rsts
async function load(): Promise<i32> {
    return 42;
}
```

## Status de Runtime

Async y await son experimentales en la documentación de v0.1.0. Se documentan aquí para que los usuarios entiendan la dirección de la sintaxis, pero los ejemplos de producción no deben depender de lowering async nativo hasta que el trabajo de runtime esté completo.
