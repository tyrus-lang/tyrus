---
title: readFileSync
description: Leia arquivos UTF-8 pelo módulo nativo tyrus:fs.
---

# readFileSync

`readFileSync` lê um arquivo pelo módulo nativo de filesystem e retorna seu conteúdo como string.

<!-- @include: ../../../.fragments/modules/fs/basic-usage.md -->

## Assinatura

<!-- @include: ../../../.fragments/modules/fs/signature.md -->

`encoding` aceita `"utf8"` e `"utf-8"`.

::: danger Falha de runtime
Se o arquivo não puder ser lido, o programa gerado escreve o erro de filesystem em stderr e encerra com status diferente de zero.
:::

## Com tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/with-explicit-types.md -->
