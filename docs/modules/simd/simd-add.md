---
title: simdAdd
description: Element-wise vectorized addition for equal-length numeric arrays.
---

# simdAdd

`simdAdd` adds corresponding elements from two equal-length arrays and returns a new array inside `Result<T[], SimdError>`.

<SignatureBlock>simdAdd&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../.fragments/modules/simd/add.md -->

If the lengths differ, `simdAdd` returns `Err` with code `ERR_SIMD_LENGTH_MISMATCH`. If the result array cannot be allocated, it returns `ERR_SIMD_OUT_OF_MEMORY`. These recoverable failures do not panic. Signed integer overflow follows Tyrus overflow checks, while unsigned arithmetic uses wrapping by default: adding `1` to `255` as `u8` produces `0`, not `256`. Supported element types are `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, and `f64`; `i128`, `u128`, `f128`, `isize`, `usize`, and `decimal` are not accepted. The compiler selects vector widths and handles remaining elements safely; the API does not promise a fixed speedup across targets.

## Errors

::: danger error
<!-- @include: ../../.fragments/modules/simd/add-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../.fragments/modules/simd/add-type-mismatch.md -->
:::
