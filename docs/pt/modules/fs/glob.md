---
title: glob
description: Encontra arquivos que correspondem a um padrão glob.
---

# glob

Compara nomes de arquivos e diretórios com um padrão glob. O padrão é resolvido automaticamente antes da comparação. Aceita `*` (corresponde a quaisquer caracteres, exceto `/`) e `**` (corresponde a qualquer quantidade de diretórios).

<SignatureBlock label="Assinatura">glob(pattern: string): string[]</SignatureBlock>

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/glob/example.md -->
