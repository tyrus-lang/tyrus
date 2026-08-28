---
title: drop
description: Libera um valor com posse antes da saída do escopo.
---

# drop

<SignatureBlock>drop(value: string): void</SignatureBlock>

<SignatureBlock>drop&lt;T&gt;(value: T[]): void</SignatureBlock>

`drop(value)` consome uma `string` ou array local e libera sua alocação imediatamente quando ela existe. Valores estáticos não precisam ser liberados. O binding não pode ser usado depois.

<!-- @include: ../../../.fragments/modules/memory/drop.md -->
