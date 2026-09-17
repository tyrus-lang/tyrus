---
title: mime
description: Gets MIME type from file extension.
---

# mime

Returns the MIME type for a file based on its extension. Returns `null` if
the extension is unknown or the path has no extension. Unlike most other `fs`
functions, this does not throw.

<SignatureBlock>mime(path: string): string?</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/mime/example.md -->
