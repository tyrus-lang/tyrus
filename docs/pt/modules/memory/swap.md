---
title: swap
description: Troca dois bindings mutáveis do mesmo tipo Copy.
---

# swap

<SignatureBlock>swap&lt;T&gt;(left: T, right: T): void</SignatureBlock>

`swap` troca os valores de dois bindings locais mutáveis do mesmo tipo `Copy`. A primeira versão aceita valores sem alocação de posse, como valores numéricos, `boolean` e `char`.

<!-- @include: ../../../.fragments/modules/memory/swap.md -->
