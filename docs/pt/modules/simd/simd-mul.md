---
title: simdMul
description: Multiplicação vetorizada elemento a elemento de arrays numéricos do mesmo tamanho.
---

# simdMul

`simdMul` multiplica os elementos correspondentes de dois arrays do mesmo tamanho e retorna um novo array em `Result<T[], SimdError>`.

<SignatureBlock>simdMul&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/mul.md -->

Os tipos aceitos são `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` e `f64`. Overflow de inteiros com sinal segue as verificações de overflow do Tyrus; a aritmética sem sinal usa wrap por padrão: multiplicar `255` por `2` como `u8` produz `254`. Diferenças de tamanho e falhas de alocação do resultado retornam valores `SimdError`.

## Erros

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-type-mismatch.md -->
:::
