---
title: binarySearch
description: "Busca un array ascendente de enteros con búsqueda binaria."
---

# binarySearch

Busca un `i32[]` ascendente y devuelve el índice zero-based como `usize?`. El resultado está ausente cuando el valor no aparece. El array debe estar ordenado de forma ascendente.

```tyrus
import { binarySearch } from "tyrus:algorithm";

const index: usize? = binarySearch([1, 2, 4, 7, 9], 7);
console.log(index ?? 99); // 3
```

La búsqueda se ejecuta en O(log n) y usa espacio auxiliar O(1).
