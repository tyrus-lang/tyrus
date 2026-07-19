---
title: tyrus:fs
description: APIs síncronas nativas de filesystem baseadas no runtime do tyrus.
---

# tyrus:fs

`tyrus:fs` expõe operações nativas de filesystem baseadas em Rust `std::fs`. Hoje ele é síncrono por design, o que simplifica scripts, geradores de projeto e ferramentas CLI.

## Imports

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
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

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message); // "hello from tyrus"
```
