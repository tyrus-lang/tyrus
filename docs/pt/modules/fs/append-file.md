---
title: appendFile
description: Acrescenta dados a um arquivo de forma assíncrona pelo módulo nativo tyrus:fs.
---

# appendFile

`appendFile` acrescenta dados em um arquivo de forma assíncrona. Se o arquivo não existir, é criado.

<!-- @include: ../../../.fragments/modules/fs/append-file/basic-usage.md -->

## Assinatura

<SignatureBlock>appendFile(path: string, data: string): Promise&lt;void&gt; throws FsError</SignatureBlock>

## Tratamento de erros

Se o arquivo não puder ser acrescentado, a promise retornada é rejeitada com um `FsError`. Trate-a com `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/append-file/error-handling.md -->
