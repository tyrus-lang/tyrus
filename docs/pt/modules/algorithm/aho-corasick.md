---
title: ahoCorasick
description: "Encontra múltiplos padrões em um texto."
---

# ahoCorasick

Busca todos os padrões em um texto e retorna pares `[endIndex, patternIndex]`. `endIndex` é o offset byte inclusivo da correspondência; os pares são ordenados por offset final e depois por índice do padrão.

```tyrus
import { ahoCorasick } from "tyrus:algorithm";

const matches: [usize, usize][] = ahoCorasick("ababa", ["aba", "ba"]);
console.log(matches[0][0], matches[0][1]); // 2 0
```

O autômato executa em O(tamanho do texto + soma dos tamanhos dos padrões + número de correspondências) e usa espaço auxiliar O(soma dos tamanhos dos padrões).
