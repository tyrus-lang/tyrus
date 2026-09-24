---
title: tyrus:simd
description: Operaciones vectorizadas explícitas sobre arrays numéricos.
---

# tyrus:simd

`tyrus:simd` ofrece operaciones vectorizadas explícitas sobre arrays numéricos. Consulta [`simdAdd`](./simd-add.md), [`simdSub`](./simd-sub.md), [`simdMul`](./simd-mul.md) y [`SimdError`](./simd-error.md).

Las operaciones de `tyrus:simd` aceptan arrays dinámicos (`T[]`). Convierte un array de tamaño fijo, como `[i32; 5]`, a `i32[]` en un binding antes de pasarlo a una función SIMD.
