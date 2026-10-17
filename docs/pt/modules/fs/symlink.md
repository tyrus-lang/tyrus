---
title: symlink
description: Cria um link simbólico.
---

# symlink

Cria um link simbólico em `link` que aponta para `original`. No Unix, `original` pode ser um arquivo ou diretório. No Windows, diretórios exigem `symlink_dir`.

<SignatureBlock label="Assinatura">symlink(original: string, link: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/symlink/example.md -->
