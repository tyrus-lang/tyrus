---
title: readlink
description: Lê o destino de um link simbólico.
---

# readlink

Retorna o caminho de destino para o qual um link simbólico aponta. Se o caminho não for um link simbólico ou não puder ser lido, retorna uma string vazia (nenhum erro é lançado).

<SignatureBlock label="Assinatura">readlink(path: string): string</SignatureBlock>

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/readlink/example.md -->
