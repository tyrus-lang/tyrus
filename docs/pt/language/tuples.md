---
title: Tuplas
description: Tipos de tupla de tamanho fixo, indexação e desestruturação.
---

# Tuplas

<!-- @include: ../../.fragments/language/collections/tuples.md -->

Tuplas viram structs nativas, não arrays JavaScript. Índices de tupla precisam ser literais inteiros, então acesso fora do intervalo é erro de compilação.

Um wildcard `_` numa posição de desestruturação descarta aquele elemento: ele ainda é extraído e liberado como qualquer outro local, mas não declara nenhum nome que o resto do escopo possa ler de volta, então um `_` posterior no mesmo padrão nunca colide com um anterior. Ler `_` depois disso é um erro comum de identificador não declarado, igual a qualquer outro nome nunca declarado.
