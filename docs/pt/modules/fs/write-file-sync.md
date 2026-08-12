---
title: writeFileSync
description: Escreve arquivos UTF-8 de forma síncrona pelo módulo nativo tyrus:fs.
---

# writeFileSync

`writeFileSync` escreve dados em um arquivo. Se o arquivo não existir, é criado; se existir, é sobrescrito.

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/basic-usage.md -->

## Assinatura

<SignatureBlock>writeFileSync(path: string, data: string): void throws FsError</SignatureBlock>

## Tratamento de erros

Se o arquivo não puder ser escrito, `writeFileSync` lança um `FsError` com um campo `code` estável. Trate-o com `try`/`catch`:

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/error-handling.md -->

## Copiar um arquivo

<!-- @include: ../../../.fragments/modules/fs/write-file-sync/copy.md -->
