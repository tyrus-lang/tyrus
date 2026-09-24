---
title: simdAdd
description: Soma vetorizada elemento a elemento de arrays numéricos do mesmo tamanho.
---

# simdAdd

`simdAdd` soma os elementos correspondentes de dois arrays do mesmo tamanho e retorna um novo array em `Result<T[], SimdError>`.

<SignatureBlock>simdAdd&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../../.fragments/modules/simd/add.md -->

Se os tamanhos forem diferentes, `simdAdd` retorna `Err` com o código `ERR_SIMD_LENGTH_MISMATCH`. Se não for possível alocar o array de resultado, retorna `ERR_SIMD_OUT_OF_MEMORY`. Essas falhas recuperáveis não provocam panic. Overflow de inteiros com sinal segue as verificações de overflow do Tyrus; a aritmética sem sinal usa wrap por padrão: somar `1` a `255` como `u8` produz `0`, não `256`. Os tipos aceitos são `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` e `f64`; `i128`, `u128`, `f128`, `isize`, `usize` e `decimal` não são aceitos. O compilador escolhe as larguras vetoriais e trata os elementos restantes com segurança; a API não promete um ganho de velocidade fixo entre alvos.

## Erros

::: danger error
<!-- @include: ../../../.fragments/modules/simd/add-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../../.fragments/modules/simd/add-type-mismatch.md -->
:::
