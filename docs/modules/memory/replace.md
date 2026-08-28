---
title: replace
description: Store a Copy value and return the previous value.
---

# replace

<SignatureBlock>replace&lt;T&gt;(destination: T, source: T): T</SignatureBlock>

`replace` stores `source` in a mutable local binding and returns the value that was previously stored there. The first version supports `Copy` types only.

<!-- @include: ../../.fragments/modules/memory/replace.md -->
