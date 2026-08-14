---
title: levenshtein
description: "Calcula a distância de edição entre duas strings."
---

# levenshtein

Retorna o número mínimo de inserções, remoções e substituições para transformar uma string em outra. A distância é medida sobre bytes UTF-8.

```tyrus
import { levenshtein } from "tyrus:algorithm";

const distance: usize = levenshtein("kitten", "sitting");
console.log(distance); // 3
```

O algoritmo executa em O(nm) e usa espaço auxiliar O(m).
