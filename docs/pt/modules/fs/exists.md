---
title: exists
description: Verifica se um caminho existe pelo módulo nativo tyrus:fs.
---

# exists

`exists` verifica se um caminho existe no sistema de arquivos e retorna um `boolean`. Ao contrário de outras funções de `fs`, `exists` nunca lança — retorna `false` para qualquer erro (arquivo inexistente, permissão negada, etc).

<!-- @include: ../../../.fragments/modules/fs/exists/basic-usage.md -->

## Assinatura

<SignatureBlock>exists(path: string): boolean</SignatureBlock>

## Observações

`exists` é a única função `fs` que não lança. Use-a para proteger outras chamadas quando deseja evitar `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/exists/with-explicit-types.md -->
