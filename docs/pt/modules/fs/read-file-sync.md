---
title: readFileSync
description: Lê arquivos UTF-8 de forma síncrona pelo módulo nativo tyrus:fs.
---

# readFileSync

`readFileSync` lê um arquivo e retorna seu conteúdo UTF-8 como string.

<SignatureBlock>readFileSync(path: string): string throws FsError</SignatureBlock>



<!-- @include: ../../../.fragments/modules/fs/read-file-sync/basic-usage.md -->
## Tratamento de erros

Se o arquivo não puder ser lido, `readFileSync` lança um `FsError` com um campo `code` estável (ex: `ERR_FS_READ_FAILED`, `ERR_FS_NOT_FOUND`) e uma `message` legível. Trate-o com `try`/`catch`:

::: danger error
<!-- @include: ../../../.fragments/modules/fs/read-file-sync/error-handling.md -->
:::

## Com tipos explícitos

<!-- @include: ../../../.fragments/modules/fs/read-file-sync/with-explicit-types.md -->
