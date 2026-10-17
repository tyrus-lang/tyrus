---
title: Map
description: Coleções Map e o tipo utilitário Record.
---

# Map

`Record<K, V>` é resolvido como um tipo de objeto fixo quando `K` é uma união de chaves literais string e como um `Map<K, V>` dinâmico quando `K` é aberto, como `string`.

## Record

<!-- @include: ../../.fragments/language/collections/record.md -->

## Map

<!-- @include: ../../.fragments/language/collections/map.md -->

`getOrInsert(key, value)` retorna uma referência mutável ao valor de `key`. A expressão alternativa é lazy e só é executada quando a chave está ausente.
