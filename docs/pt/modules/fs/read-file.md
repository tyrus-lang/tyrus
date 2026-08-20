---
title: readFile
description: Lê arquivos UTF-8 de forma assíncrona pelo módulo nativo tyrus:fs.
---

# readFile

`readFile` lê um arquivo de forma assíncrona e retorna um `Promise<string>` com o conteúdo UTF-8 do arquivo.

<SignatureBlock>readFile(path: string): Promise&lt;string&gt; throws FsError</SignatureBlock>

<!-- @include: ../../../.fragments/modules/fs/read-file/basic-usage.md -->

## Tratamento de erros

Se o arquivo não puder ser lido, a promise retornada é rejeitada com um `FsError`. O erro possui um campo `code` estável (ex: `ERR_FS_READ_FAILED`, `ERR_FS_NOT_FOUND`) e uma `message` legível. Trate-o com `try`/`catch`:

::: danger error
<!-- @include: ../../../.fragments/modules/fs/read-file/error-handling.md -->
:::

## Com tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/read-file/with-explicit-types.md -->
