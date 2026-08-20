---
title: SparseTable
description: "Tabela RMQ imutável de tyrus:algorithm."
---

# SparseTable

`SparseTable` pré-computa uma tabela imutável de mínimo por intervalo sobre um array de tamanho fixo de inteiros de 32 bits, respondendo consultas de mínimo em O(1) após um pré-processamento de O(n log n).

## Construção

| Sintaxe | Descrição |
|---------|-----------|
| `SparseTable(data)` | Constrói uma tabela RMQ sobre os valores em `data` |

A tabela é construída a partir de um array não genérico de valores `i32`. As posições são indexadas a partir de zero, de `0` a `len - 1`. O comprimento pode ser zero. Uma vez construída, a tabela é imutável: use `SegmentTree` quando precisar de atualizações pontuais.

## Métodos

| Método | Assinatura | Retorna | Descrição |
|--------|------------|---------|-----------|
| `query` | `(from: usize, to: usize) => i32` | `i32` | Retorna o mínimo do intervalo `[from, to)` |
| `len` | `() => usize` | `usize` | Retorna o número de posições |
| `isEmpty` | `() => boolean` | `boolean` | Se a tabela não tem posições |

Os intervalos usam limite superior exclusivo: `query(from, to)` retorna o mínimo dos elementos nas posições `from` até `to - 1`, então `query(0, len)` é o mínimo sobre todas as posições. `query` aborta com erro de runtime quando `from >= to` ou `to > len`.

## Complexidade

| Operação | Complexidade Temporal |
|----------|-----------------------|
| `query` | O(1) |
| `len` | O(1) |
| `isEmpty` | O(1) |

## Exemplos

### Construção

```tyrus
import { SparseTable } from "tyrus:algorithm";

const st = SparseTable([7, 2, 9, 1, 5, 8, 3]);
```

### query

```tyrus
const st = SparseTable([7, 2, 9, 1, 5, 8, 3]);

console.log(st.query(0, 7));  // minimum of all seven values
console.log(st.query(0, 3));  // min(7, 2, 9)
console.log(st.query(2, 5));  // min(9, 1, 5)
console.log(st.query(1, 2));  // 2
```

### len e isEmpty

```tyrus
const empty: i32[] = [];
const st = SparseTable(empty);

console.log(st.isEmpty());  // true
console.log(st.len());      // 0
```
