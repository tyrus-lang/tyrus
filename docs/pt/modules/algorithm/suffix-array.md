---
title: suffixArray
description: "Construção de suffix array para strings de tyrus:algorithm."
---

# suffixArray

`suffixArray(text: string): usize[]` retorna o índice inicial de cada sufixo de `text`, ordenados lexicograficamente pela comparação dos bytes do sufixo. O resultado é um array novo de propriedade do chamador, com uma entrada por caractere da entrada; seu primeiro elemento é o índice inicial do menor sufixo. É uma função livre de `tyrus:algorithm`, importada como qualquer outro nome desse módulo.

## Função

| Assinatura | Retorna | Descrição |
|------------|---------|-----------|
| `suffixArray(text: string)` | `usize[]` | Índice inicial de cada sufixo, ordenado lexicograficamente |

## Complexidade

| Operação | Complexidade Temporal |
|----------|-----------------------|
| construção | O(n² log n) — ordenação direta de sufixos |
| memória | O(n) |

## Exemplos

### banana

```tyrus
import { suffixArray } from "tyrus:algorithm";

const indices = suffixArray("banana");

console.log(indices);  // [5, 3, 1, 0, 4, 2]
```

### vazio e um único caractere

```tyrus
const empty = suffixArray("");
console.log(empty.length);  // 0

const single = suffixArray("a");
console.log(single);  // [0]
```

### importação por namespace

```tyrus
import * as alg from "tyrus:algorithm";

const indices = alg.suffixArray("mississippi");
console.log(indices[0]);   // 10
console.log(indices[10]);  // 2
```
