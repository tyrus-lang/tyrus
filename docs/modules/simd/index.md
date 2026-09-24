---
title: tyrus:simd
description: Explicit vectorized operations over numeric arrays.
---

# tyrus:simd

`tyrus:simd` provides explicit vectorized operations over numeric arrays. See [`simdAdd`](./simd-add.md), [`simdSub`](./simd-sub.md), [`simdMul`](./simd-mul.md), and [`SimdError`](./simd-error.md).

`tyrus:simd` operations accept dynamic arrays (`T[]`). Convert a fixed-size array such as `[i32; 5]` to `i32[]` in a binding before passing it to a SIMD function.
