---
title: quickselect
description: "Seleciona o k-ésimo menor valor em um array de inteiros."
---

# quickselect

Seleciona o valor na posição zero-based `k` da ordem crescente sem ordenar o array inteiro. A entrada é um `i32[]`; o resultado é `i32?` e fica ausente quando `k` está fora do array.

```tyrus
import { quickselect } from "tyrus:algorithm";

const value: i32? = quickselect([7, 1, 4, 9, 2], 2);
console.log(value ?? -1); // 4
```

A complexidade média é O(n), com O(n²) no pior caso e espaço auxiliar O(1).
