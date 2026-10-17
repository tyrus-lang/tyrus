---
title: Tuplas
description: Tipos de tupla de tamaño fijo, indexación y desestructuración.
---

# Tuplas

<!-- @include: ../../.fragments/language/collections/tuples.md -->

Las tuplas se traducen a structs nativos, no a arrays de JavaScript. Los índices de tupla deben ser literales enteros, por lo que un acceso fuera de rango es un error de compilación.

Un wildcard `_` en una posición de desestructuración descarta ese elemento: igual se extrae y se libera como cualquier otra variable local, pero no declara ningún nombre que el resto del ámbito pueda volver a leer, así que un `_` posterior en el mismo patrón nunca choca con uno anterior. Leer `_` después es un error común de identificador no declarado, igual que cualquier otro nombre nunca declarado.
