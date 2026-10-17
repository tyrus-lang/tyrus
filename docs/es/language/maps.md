---
title: Map
description: Colecciones Map y el tipo de utilidad Record.
---

# Map

`Record<K, V>` se resuelve como un tipo de objeto fijo cuando `K` es una unión de claves literales string y como un `Map<K, V>` dinámico cuando `K` es abierto, como `string`.

## Record

<!-- @include: ../../.fragments/language/collections/record.md -->

## Map

<!-- @include: ../../.fragments/language/collections/map.md -->

`getOrInsert(key, value)` devuelve una referencia mutable al valor de `key`. La expresión alternativa es lazy y solo se ejecuta cuando falta la clave.
