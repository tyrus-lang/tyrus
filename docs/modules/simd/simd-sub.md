---
title: simdSub
description: Element-wise vectorized subtraction for equal-length numeric arrays.
---

# simdSub

`simdSub` subtracts corresponding elements in the right array from the left array and returns a new array inside `Result<T[], SimdError>`.

<SignatureBlock>simdSub&lt;T&gt;(left: T[], right: T[]): Result&lt;T[], SimdError&gt;</SignatureBlock>

<!-- @include: ../../.fragments/modules/simd/sub.md -->

The supported element types are `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, `u64`, `f32`, and `f64`. Signed integer overflow follows Tyrus overflow checks, while unsigned arithmetic uses wrapping by default: subtracting `1` from `0` as `u8` produces `255`. Input length mismatch and result allocation failure return `SimdError` values.

## Errors

::: danger error
<!-- @include: ../../.fragments/modules/simd/sub-length-mismatch.md -->
:::

::: danger error
<!-- @include: ../../.fragments/modules/simd/sub-type-mismatch.md -->
:::
