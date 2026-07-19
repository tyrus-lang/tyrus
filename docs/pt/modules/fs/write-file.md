---
title: writeFileSync
description: Escreva arquivos UTF-8 pelo módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escreve dados string em um arquivo pelo módulo nativo de filesystem.

<!-- @include: ../../../.fragments/modules/fs/write-file-basic.md -->

## Assinatura

<!-- @include: ../../../.fragments/modules/fs/write-file-signature.md -->

O argumento `encoding` é obrigatório e aceita `"utf8"` e `"utf-8"`.

::: warning Mantenha stdout limpo
Use escrita de arquivos para artefatos e `console.log` para saída normal do programa. Erros de filesystem em runtime são escritos em stderr.
:::

## Copiar um arquivo

<!-- @include: ../../../.fragments/modules/fs/write-file-copy.md -->
