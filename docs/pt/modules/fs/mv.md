---
title: mv
description: Move (renomeia) um arquivo ou diretório.
---

# mv

Move (renomeia) um arquivo ou diretório de `src` para `dest`. A operação renomeia o item no mesmo sistema de arquivos; entre dispositivos, o arquivo é copiado e depois removido.

<SignatureBlock label="Assinatura">mv(src: string, dest: string): Result&lt;void, FsError&gt;</SignatureBlock>

A operação retorna `Err(FsError)` quando falha; inspecione com `match` ou propague com `?`.

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/mv/basic-usage.md -->
