---
title: simdMul
description: Multiplicación vectorizada elemento a elemento de arrays numéricos del mismo tamaño.
---

# simdMul

`simdMul` multiplica los elementos correspondientes de dos arrays del mismo tamaño y devuelve un array nuevo dentro de `Result<T[], SimdError>`.

<SignatureBlock>simdMul&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/mul.md -->

Los tipos aceptados son `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` y `f64`. El desbordamiento de enteros con signo sigue las comprobaciones de Tyrus; la aritmética sin signo usa wrap por defecto: multiplicar `255` por `2` como `u8` produce `254`. Las diferencias de longitud y los fallos al asignar el resultado devuelven valores `SimdError`.

## Errores

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-type-mismatch.md -->
:::
