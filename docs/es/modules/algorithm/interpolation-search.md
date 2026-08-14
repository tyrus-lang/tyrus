---
title: interpolationSearch
description: "Busca arrays de enteros uniformemente distribuidos por interpolación."
---

# interpolationSearch

Busca un `i32[]` ascendente estimando la posición del objetivo a partir de los valores en los límites actuales. Devuelve un `usize?` zero-based, o ausencia cuando falta el objetivo. El array debe estar ordenado de forma ascendente.

```tyrus
import { interpolationSearch } from "tyrus:algorithm";

const index: usize? = interpolationSearch([1, 2, 4, 7, 9], 4);
console.log(index ?? 99); // 2
```

La complejidad media es O(log log n) para valores uniformemente distribuidos, con O(n) en el peor caso y espacio auxiliar O(1).
