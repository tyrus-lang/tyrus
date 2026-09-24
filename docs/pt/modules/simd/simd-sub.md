---
title: simdSub
description: Subtração vetorizada elemento a elemento de arrays numéricos do mesmo tamanho.
---

# simdSub

`simdSub` subtrai cada elemento do array à direita do elemento correspondente do array à esquerda e retorna um novo array em `Result<T[], SimdError>`.

<SignatureBlock>simdSub&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/sub.md -->

Os tipos aceitos são `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` e `f64`. Overflow de inteiro com sinal segue as checagens do runtime da linguagem; a subtração sem sinal faz wrap. Diferenças de tamanho e falhas de alocação do resultado retornam valores `SimdError`.

## Erros

::: danger error
<!-- @include: ../../../.fragments/modules/simd/sub-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/sub-type-mismatch.md -->
:::
