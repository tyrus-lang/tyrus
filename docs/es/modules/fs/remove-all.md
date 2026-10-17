---
title: removeAll
description: Recursively removes a directory and all its contents.
---

# removeAll

Recursively removes a directory and all of its contents. This is equivalent to `rm(path, { recursive: true })` but does not accept options.

<SignatureBlock label="Firma">removeAll(path: string): Result&lt;void, FsError&gt;</SignatureBlock>

La operación devuelve `Err(FsError)` si falla; inspecciónela con `match` o propáguela con `?`.

## Example

<!-- @include: ../../../.fragments/modules/fs/remove-all/basic-usage.md -->
