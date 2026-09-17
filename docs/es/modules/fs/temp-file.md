---
title: tempFile
description: Creates a temporary file and returns its path.
---

# tempFile

Creates a new temporary file and returns its path. The file exists (empty) on
return and is not automatically cleaned up.

<SignatureBlock>tempFile(): string throws FsError</SignatureBlock>

## Example

<!-- @include: ../../../.fragments/modules/fs/temp-file/example.md -->
