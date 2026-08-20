---
title: readFile
description: Read UTF-8 files asynchronously through the native tyrus:fs module.
---

# readFile

`readFile` reads a file asynchronously and returns a `Promise<string>` with the file's UTF-8 contents.

<SignatureBlock>readFile(path: string): Promise&lt;string&gt; throws FsError</SignatureBlock>

<!-- @include: ../../.fragments/modules/fs/read-file/basic-usage.md -->

## Error Handling

If the file cannot be read, the returned promise is rejected with an `FsError`. The error has a stable `code` field (e.g. `ERR_FS_READ_FAILED`, `ERR_FS_NOT_FOUND`) and a human-readable `message`. Catch it with `try`/`catch`:

::: danger error
<!-- @include: ../../.fragments/modules/fs/read-file/error-handling.md -->
:::

## With Explicit Types

<!-- @include: ../../.fragments/modules/fs/read-file/with-explicit-types.md -->
