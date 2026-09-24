---
title: tyrus:simd
description: Operações vetorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` oferece operações vetorizadas explícitas sobre arrays numéricos. Consulte [`simdAdd`](./simd-add.md), [`simdSub`](./simd-sub.md), [`simdMul`](./simd-mul.md) e [`SimdError`](./simd-error.md).

As operações de `tyrus:simd` aceitam arrays dinâmicos (`T[]`). Converta um array de tamanho fixo, como `[i32; 5]`, para `i32[]` em um binding antes de passá-lo a uma função SIMD.
