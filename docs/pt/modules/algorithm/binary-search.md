---
title: binarySearch
description: "Busca um array crescente de inteiros com busca binária."
---

# binarySearch

Busca um `i32[]` crescente e retorna o índice zero-based como `usize?`. O resultado fica ausente quando o valor não ocorre. O array já deve estar ordenado em ordem crescente.

```tyrus
import { binarySearch } from "tyrus:algorithm";

const index: usize? = binarySearch([1, 2, 4, 7, 9], 7);
console.log(index ?? 99); // 3
```

A busca executa em O(log n) e usa espaço auxiliar O(1).
