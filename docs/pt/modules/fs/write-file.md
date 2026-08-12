---
title: writeFile
description: Escreve arquivos UTF-8 de forma assíncrona pelo módulo nativo tyrus:fs.
---

# writeFile

`writeFile` escreve dados em um arquivo de forma assíncrona. Se o arquivo não existir, é criado; se existir, é sobrescrito.

<!-- @include: ../../../.fragments/modules/fs/write-file/basic-usage.md -->

## Assinatura

<SignatureBlock>writeFile(path: string, data: string): Promise&lt;void&gt; throws FsError</SignatureBlock>

## Tratamento de erros

Se o arquivo não puder ser escrito, a promise retornada é rejeitada com um `FsError`. Trate-a com `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/write-file/error-handling.md -->

## Copiar um arquivo

<!-- @include: ../../../.fragments/modules/fs/write-file/copy.md -->
