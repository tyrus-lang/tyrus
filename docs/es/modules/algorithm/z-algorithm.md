---
title: zAlgorithm
description: "Construye el array de coincidencias de prefijos de una cadena."
---

# zAlgorithm

Devuelve un `usize[]` donde cada posición almacena la longitud del prefijo más largo de la entrada que comienza en esa posición. El primer valor siempre es cero.

```tyrus
import { zAlgorithm } from "tyrus:algorithm";

const values: usize[] = zAlgorithm("aabcaab");
console.log(values[1], values[4]); // 1 3
```

## Resultado para estudio

<!-- @include: ../../../.fragments/modules/algorithm/z-algorithm/study-result.md -->

El algoritmo se ejecuta en O(n) y usa O(n) de espacio para el resultado.
