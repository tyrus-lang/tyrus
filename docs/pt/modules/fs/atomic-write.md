---
title: atomicWrite
description: Grava um arquivo de forma atômica.
---

# atomicWrite

Grava dados em um arquivo de forma atômica: primeiro em um arquivo temporário e depois renomeia esse arquivo para o caminho de destino. Isso evita gravações parciais em caso de falha.

<SignatureBlock label="Assinatura">atomicWrite(path: string, data: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/atomic-write/example.md -->
