---
title: Exponential Search
description: "Busca um array crescente de inteiros expandindo o intervalo exponencialmente."
---

# Exponential Search

Encontra um valor em um `i32[]` crescente expandindo o intervalo exponencialmente e depois aplicando busca binária. Retorna o índice zero-based como `usize?` ou ausência quando o alvo não existe.

```tyrus
import { exponentialSearch } from "tyrus:algorithm";

const index: usize? = exponentialSearch([1, 2, 4, 7, 9], 9);
console.log(index ?? 99); // 4
```

## Resultado de estudo

`exponentialSearchInfo` retorna um `ExponentialSearchInfo` com as expansões bem-sucedidas e o intervalo final semiaberto pesquisado pela busca binária.

<!-- @include: ../../../.fragments/modules/algorithm/exponential-search/study-result.md -->

A busca executa em O(log n) e usa espaço auxiliar O(1).
