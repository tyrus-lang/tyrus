---
title: chown
description: Changes file ownership.
---

# chown

Altera o proprietário e o grupo de um arquivo ou diretório. Em plataformas que não são Unix, retorna `Err` com o código `ERR_FS_CHOWN_FAILED`.

<SignatureBlock label="Assinatura">chown(path: string, uid: u32, gid: u32): Result&lt;void, FsError&gt;</SignatureBlock>

## Parameters

- `path`, the file path to change.
- `uid`, the new user ID.
- `gid`, the new group ID.

## Example

<!-- @include: ../../../.fragments/modules/fs/chown/example.md -->
