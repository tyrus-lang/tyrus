---
title: ahoCorasick
description: "Encuentra múltiples patrones en un texto."
---

# ahoCorasick

Busca todos los patrones en un texto y devuelve pares `[endIndex, patternIndex]`. `endIndex` es el offset de byte inclusivo de la coincidencia; los pares se ordenan por offset final y después por índice del patrón.

```tyrus
import { ahoCorasick } from "tyrus:algorithm";

const matches: [usize, usize][] = ahoCorasick("ababa", ["aba", "ba"]);
console.log(matches[0][0], matches[0][1]); // 2 0
```

El autómata se ejecuta en O(longitud del texto + suma de longitudes de patrones + número de coincidencias) y usa espacio auxiliar O(suma de longitudes de patrones).
