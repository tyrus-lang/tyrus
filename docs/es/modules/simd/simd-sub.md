---
title: simdSub
description: Resta vectorizada elemento a elemento de arrays numéricos del mismo tamaño.
---

# simdSub

`simdSub` resta cada elemento del array derecho del elemento correspondiente del array izquierdo y devuelve un array nuevo dentro de `Result<T[], SimdError>`.

<SignatureBlock>simdSub&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/sub.md -->

Los tipos aceptados son `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` y `f64`. El desbordamiento de enteros con signo sigue las comprobaciones de Tyrus; la aritmética sin signo usa wrap por defecto: restar `1` a `0` como `u8` produce `255`. Las diferencias de longitud y los fallos al asignar el resultado devuelven valores `SimdError`.

## Errores

::: danger error
<!-- @include: ../../../.fragments/modules/simd/sub-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/sub-type-mismatch.md -->
:::
