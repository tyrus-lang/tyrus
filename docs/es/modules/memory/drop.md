---
title: drop
description: Libera un valor con propiedad antes de salir del ámbito.
---

# drop

<SignatureBlock>drop(value: string): void</SignatureBlock>

<SignatureBlock>drop&lt;T&gt;(value: T[]): void</SignatureBlock>

`drop(value)` consume un `string` o array local y libera su asignación inmediatamente cuando existe. Los valores estáticos no necesitan liberación. El binding no puede usarse después.

<!-- @include: ../../../.fragments/modules/memory/drop.md -->
