---
title: tyrus:simd
description: Explicit vectorized operations over numeric arrays.
---

# tyrus:simd

`tyrus:simd` provides explicit vectorized operations over arrays. `simd.add` accepts equal-length arrays of `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, or `f64`, and returns a new array inside `Result<T[], SimdError>`. Signed integer overflow follows the language runtime checks, while unsigned addition wraps.

## Addition

Import the module namespace and the error interface:

<!-- @include: ../../.fragments/modules/simd/add.md -->

If the lengths differ, `add` returns `Err` with code `ERR_SIMD_LENGTH_MISMATCH`. If the result array cannot be allocated, it returns `ERR_SIMD_OUT_OF_MEMORY`. The operation does not panic for these recoverable failures. Other numeric types, including `i128`, `u128`, `f128`, `isize`, `usize`, and `decimal`, are not accepted.

The implementation processes full vector-width groups and handles any remaining elements safely. The available element types and widths are selected by the compiler; this API does not promise a fixed speedup across targets.
