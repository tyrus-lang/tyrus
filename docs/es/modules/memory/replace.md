---
title: replace
description: Almacena un valor Copy y devuelve el valor anterior.
---

# replace

<SignatureBlock>replace&lt;T&gt;(destination: T, source: T): T</SignatureBlock>

`replace` almacena `source` en un binding local mutable y devuelve el valor que estaba almacenado antes. La primera versión admite solo tipos `Copy`.

<!-- @include: ../../../.fragments/modules/memory/replace.md -->
