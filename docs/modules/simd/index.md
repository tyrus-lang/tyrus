---
title: tyrus:simd
description: Explicit vectorized operations over numeric arrays.
---

# tyrus:simd

`tyrus:simd` provides explicit vectorized operations over arrays. The first operation is `simd.add`, which accepts `f32[]` or `f64[]` arrays of equal length and returns a new array inside `Result<T[], SimdError>`.

## Addition

Import the module namespace and the error interface:

<!-- @include: ../../.fragments/modules/simd/add.md -->

If the lengths differ, `add` returns `Err` with code `ERR_SIMD_LENGTH_MISMATCH`. If the result array cannot be allocated, it returns `ERR_SIMD_OUT_OF_MEMORY`. The operation does not panic for these recoverable failures.

The implementation processes full vector-width groups and handles any remaining elements safely. The available element types and widths are selected by the compiler; this API does not promise a fixed speedup across targets.
