---
title: atomicWrite
description: Writes a file atomically.
---

# atomicWrite

Writes data to a file atomically by first writing to a temporary file and then renaming it to the target path. This prevents partial writes in case of failure.

<SignatureBlock label="Assinatura">atomicWrite(path: string, data: string): Result&lt;void, FsError&gt;</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/atomic-write/example.md -->
