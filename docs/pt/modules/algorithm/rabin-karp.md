---
title: rabinKarp
description: "Encontra ocorrências de substring com rolling hash."
---

# rabinKarp

Retorna todos os offsets byte zero-based onde `pattern` ocorre em `text`. Correspondências de hash são verificadas contra os bytes originais, portanto colisões não produzem resultados falsos.

```tyrus
import { rabinKarp } from "tyrus:algorithm";

const matches: usize[] = rabinKarp("ababa", "ba");
console.log(matches[0], matches[1]); // 1 3
```

A complexidade esperada é O(n + m), com espaço auxiliar O(1) além do resultado.
