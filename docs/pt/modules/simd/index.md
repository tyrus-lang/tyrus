---
title: tyrus:simd
description: Operações vetorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` oferece operações vetorizadas explícitas sobre arrays. A primeira operação é `simd.add`, que recebe arrays `f32[]` ou `f64[]` de mesmo tamanho e retorna um novo array em `Result<T[], SimdError>`.

## Soma

Importe o namespace do módulo e a interface de erro:

<!-- @include: ../../../.fragments/modules/simd/add.md -->

Se os tamanhos forem diferentes, `add` retorna `Err` com o código `ERR_SIMD_LENGTH_MISMATCH`. Se não for possível alocar o array de resultado, retorna `ERR_SIMD_OUT_OF_MEMORY`. Essas falhas recuperáveis não provocam panic.

A implementação processa grupos completos da largura vetorial e trata com segurança os elementos restantes. Os tipos de elemento e as larguras disponíveis são escolhidos pelo compilador; esta API não promete um ganho de velocidade fixo entre alvos.
