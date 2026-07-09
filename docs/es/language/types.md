---
title: Tipos
description: Vista general de tipos primitivos, opcionales, objeto, array, tupla, union y función en rsts.
---

# Tipos

rsts usa anotaciones de tipo con forma TypeScript y semántica nativa aplicada por el compilador.

## Tipos Primitivos

Primitivos comunes incluyen `i32`, `i64`, `f32`, `f64`, `boolean`, `string`, `void`, `unknown` y `never`.

```rsts
const answer: i32 = 42;
const enabled: boolean = true;
const label: string = "rsts";
```

## Tipos Opcionales

```rsts
const name: string? = getName();
const label: string = name ?? "anonymous";
```

Los valores opcionales deben comprobarse, narrowed o tratarse explícitamente antes de usarse.

## Tipos de Objeto

```rsts
interface Account {
    id: i32;
    email: string;
}
```

Los literales de objeto se comprueban estructuralmente contra declaraciones de interface.

## Arrays y Tuplas

Arrays y tuplas usan anotaciones con forma TypeScript y comprobaciones nativas.

```rsts
const scores: i32[] = [10, 20, 30];
const point: [i32, i32] = [10, 20];
```

## Tipos de Función

Las firmas de función incluyen tipos de parámetros y retorno.

```rsts
function double(value: i32): i32 {
    return value * 2;
}
```

## Status

El type checker es la fuente de verdad tanto para diagnósticos de la CLI como para diagnósticos del Language Server. Algunos patrones avanzados de TypeScript pueden parsearse antes de tener code generation nativo completo.
