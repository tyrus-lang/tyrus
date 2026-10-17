---
title: search
description: Busca arquivos que correspondem a um padrão.
---

# search

Busca arquivos que correspondem a um padrão glob, opcionalmente de forma recursiva.

<SignatureBlock label="Assinatura">search(pattern: string, options?: SearchOptions): Result&lt;string[], FsError&gt;</SignatureBlock>

## Opções

`SearchOptions` é uma interface com dois campos opcionais:

- `recursive?: boolean`: quando `true`, busca recursivamente nos subdiretórios. O padrão é `false`.
- `maxResults?: u32`: número máximo de resultados retornados. Por padrão, não há limite.


## Exemplo

<!-- @include: ../../../.fragments/modules/fs/search/example.md -->
