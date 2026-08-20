---
title: kmpSearch
description: "Encuentra todas las coincidencias exactas con preprocesamiento de prefijos."
---

# kmpSearch

Devuelve todos los offsets de byte zero-based donde `pattern` aparece en `text`. Un patrón vacío coincide en cada límite, por lo que el resultado contiene offsets de `0` a `text.length`.

```tyrus
import { kmpSearch } from "tyrus:algorithm";

const matches: usize[] = kmpSearch("ababa", "aba");
console.log(matches[0], matches[1]); // 0 2
```

## Resultado para estudio

<!-- @include: ../../../.fragments/modules/algorithm/kmp-search/study-result.md -->

El algoritmo se ejecuta en O(n + m) y usa espacio auxiliar O(m).
