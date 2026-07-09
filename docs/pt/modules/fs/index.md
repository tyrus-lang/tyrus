---
title: rsts:fs
description: APIs síncronas nativas de filesystem baseadas no runtime do rsts.
---

# rsts:fs

`rsts:fs` expõe operações nativas de filesystem baseadas em Rust `std::fs`. Hoje ele é síncrono por design, o que simplifica scripts, geradores de projeto e ferramentas CLI.

## Imports

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";
```

## Funções

| Função | Assinatura | Finalidade |
|--------|------------|------------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Lê um arquivo UTF-8 como string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Escreve uma string em um arquivo. |

::: warning Erros de arquivo abortam o programa
Falhas de filesystem hoje são falhas de runtime. Elas imprimem um erro em stderr e encerram com status diferente de zero.
:::

## Exemplo

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

writeFileSync("message.txt", "hello from rsts", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message);
```
