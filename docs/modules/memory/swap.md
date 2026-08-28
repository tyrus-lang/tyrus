---
title: swap
description: Exchange two mutable bindings of the same Copy type.
---

# swap

<SignatureBlock>swap&lt;T&gt;(left: T, right: T): void</SignatureBlock>

`swap` exchanges the values of two mutable local bindings of the same `Copy` type. The first version supports values that have no owned allocation, such as numeric values, `boolean`, and `char`.

<!-- @include: ../../.fragments/modules/memory/swap.md -->
