---
title: tyrus:fs
description: APIs síncronas nativas de filesystem baseadas no runtime do tyrus.
---

# tyrus:fs

`tyrus:fs` expõe operações nativas de filesystem baseadas em Rust `std::fs`. Hoje ele é síncrono por design, o que simplifica scripts, geradores de projeto e ferramentas CLI.

## Imports

<!-- @include: ../../../.fragments/modules/fs/imports.md -->

## Funções

| Função | Assinatura | Finalidade |
|--------|------------|------------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Lê um arquivo UTF-8 como string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Escreve uma string em um arquivo. |

::: warning Erros de arquivo abortam o programa
Falhas de filesystem hoje são falhas de runtime. Elas imprimem um erro em stderr e encerram com status diferente de zero.
:::

## Caminhos multiplataforma

Todo caminho passado para `readFileSync`/`writeFileSync` é resolvido de forma transparente antes de chegar ao sistema operacional, sem exigir nenhum import de módulo `path`:

- **Separadores**: uma contrabarra escrita no estilo Windows (`"data\\file.txt"`) é normalizada para barra normal no Linux/macOS. O próprio Windows já aceita nativamente as duas formas, então nada muda lá.
- **Segmentos relativos**: `./` e `../` são resolvidos contra o diretório de trabalho atual — `sub/../file.txt` e `file.txt` apontam para o mesmo lugar, e nenhum dos dois exige que `sub` de fato exista no disco.

Esta é uma resolução **lexical** — a mesma semântica de `path.resolve` do Node — não uma canonicalização de sistema de arquivos: ela nunca toca o sistema de arquivos e nunca exige que o caminho já exista. Exigir existência quebraria toda chamada que cria um arquivo novo, que é o caso comum de `writeFileSync`.

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/example.md -->
