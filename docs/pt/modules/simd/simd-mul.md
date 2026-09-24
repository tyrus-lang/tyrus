---
title: simdMul
description: Multiplicação vetorizada elemento a elemento de arrays numéricos do mesmo tamanho.
---

# simdMul

`simdMul` multiplica os elementos correspondentes de dois arrays do mesmo tamanho e retorna um novo array em `Result<T[], SimdError>`.

<SignatureBlock>simdMul&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/mul.md -->

Os tipos aceitos são `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` e `f64`. Overflow de inteiro com sinal segue as checagens do runtime da linguagem; a multiplicação sem sinal faz wrap. Diferenças de tamanho e falhas de alocação do resultado retornam valores `SimdError`.

## Erros

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/mul-type-mismatch.md -->
:::
