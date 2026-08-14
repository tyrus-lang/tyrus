---
title: boyerMoore
description: "Encontra ocorrências de substring com a regra do mau caractere."
---

# boyerMoore

Retorna todos os offsets byte zero-based onde `pattern` ocorre em `text`, pulando comparações por meio de um deslocamento baseado no mau caractere.

```tyrus
import { boyerMoore } from "tyrus:algorithm";

const matches: usize[] = boyerMoore("ababa", "aba");
console.log(matches[0], matches[1]); // 0 2
```

A busca usa tempo O(nm) no pior caso e espaço auxiliar O(1) para sua tabela de bytes.
