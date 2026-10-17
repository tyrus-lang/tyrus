---
title: chown
description: Changes file ownership.
---

# chown

Cambia el propietario y el grupo de un archivo o directorio. En plataformas que no son Unix, devuelve `Err` con el código `ERR_FS_CHOWN_FAILED`.

<SignatureBlock label="Firma">chown(path: string, uid: u32, gid: u32): Result&lt;void, FsError&gt;</SignatureBlock>

## Parameters

- `path`, the file path to change.
- `uid`, the new user ID.
- `gid`, the new group ID.

## Example

<!-- @include: ../../../.fragments/modules/fs/chown/example.md -->
