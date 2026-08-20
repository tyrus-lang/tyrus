---
title: zAlgorithm
description: "Constrói o array de correspondência de prefixos de uma string."
---

# zAlgorithm

Retorna um `usize[]` em que cada posição armazena o tamanho do maior prefixo da entrada que começa naquela posição. O primeiro valor é sempre zero.

```tyrus
import { zAlgorithm } from "tyrus:algorithm";

const values: usize[] = zAlgorithm("aabcaab");
console.log(values[1], values[4]); // 1 3
```

## Resultado para estudo

<!-- @include: ../../../.fragments/modules/algorithm/z-algorithm/study-result.md -->

O algoritmo executa em O(n) e usa O(n) de espaço para o resultado.
