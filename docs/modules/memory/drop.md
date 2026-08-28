---
title: drop
description: Release an owned value before scope exit.
---

# drop

<SignatureBlock>drop(value: string): void</SignatureBlock>

<SignatureBlock>drop&lt;T&gt;(value: T[]): void</SignatureBlock>

`drop(value)` consumes a local `string` or array and releases its allocation immediately when it has one. Static values need no release. The binding cannot be used afterward.

<!-- @include: ../../.fragments/modules/memory/drop.md -->
