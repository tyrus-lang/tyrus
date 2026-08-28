---
title: replace
description: Armazena um valor Copy e retorna o valor anterior.
---

# replace

<SignatureBlock>replace&lt;T&gt;(destination: T, source: T): T</SignatureBlock>

`replace` armazena `source` em um binding local mutável e retorna o valor antes armazenado nele. A primeira versão aceita apenas tipos `Copy`.

<!-- @include: ../../../.fragments/modules/memory/replace.md -->
