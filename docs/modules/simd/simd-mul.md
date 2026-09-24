---
title: simdMul
description: Element-wise vectorized multiplication for equal-length numeric arrays.
---

# simdMul

`simdMul` multiplies corresponding elements from two equal-length arrays and returns a new array inside `Result<T[], SimdError>`.

<SignatureBlock>simdMul&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../.fragments/modules/simd/mul.md -->

The supported element types are `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, and `f64`. Signed integer overflow follows Tyrus overflow checks, while unsigned arithmetic uses wrapping by default: multiplying `255` by `2` as `u8` produces `254`. Input length mismatch and result allocation failure return `SimdError` values.

## Errors

::: danger error
<!-- @include: ../../.fragments/modules/simd/mul-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../.fragments/modules/simd/mul-type-mismatch.md -->
:::
