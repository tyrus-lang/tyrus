---
title: writeFileSync
description: Write UTF-8 files synchronously through the native tyrus:fs module.
---

# writeFileSync

`writeFileSync` writes string data to a file. If the file does not exist, it is created; if it exists, it is overwritten.

<!-- @include: ../../.fragments/modules/fs/write-file-sync/basic-usage.md -->

## Signature

<SignatureBlock>writeFileSync(path: string, data: string): void throws FsError</SignatureBlock>

## Error Handling

If the file cannot be written, `writeFileSync` throws an `FsError` with a stable `code` field. Catch it with `try`/`catch`:

<!-- @include: ../../.fragments/modules/fs/write-file-sync/error-handling.md -->

## Copy a File

<!-- @include: ../../.fragments/modules/fs/write-file-sync/copy.md -->
