---
title: tyrus:simd
description: Operações vetorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` oferece operações vetorizadas explícitas sobre arrays. `simd.add` aceita arrays de mesmo tamanho de `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32` ou `f64` e retorna um novo array em `Result<T[], SimdError>`. Overflow de inteiro com sinal segue as checagens do runtime da linguagem; a soma sem sinal faz wrap.

## Soma

Importe o namespace do módulo e a interface de erro:

<!-- @include: ../../../.fragments/modules/simd/add.md -->

Se os tamanhos forem diferentes, `add` retorna `Err` com o código `ERR_SIMD_LENGTH_MISMATCH`. Se não for possível alocar o array de resultado, retorna `ERR_SIMD_OUT_OF_MEMORY`. Essas falhas recuperáveis não provocam panic. Outros tipos numéricos, incluindo `i128`, `u128`, `f128`, `isize`, `usize` e `decimal`, não são aceitos.

A implementação processa grupos completos da largura vetorial e trata com segurança os elementos restantes. Os tipos de elemento e as larguras disponíveis são escolhidos pelo compilador; esta API não promete um ganho de velocidade fixo entre alvos.
