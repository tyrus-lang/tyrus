---
title: writeFileSync
description: Write UTF-8 files through the native tyrus:fs module.
---

# writeFileSync

`writeFileSync` writes string data to a file through the native filesystem module.

<!-- @include: ../../.fragments/modules/fs/write-file-basic.md -->

## Signature

<!-- @include: ../../.fragments/modules/fs/write-file-signature.md -->

The `encoding` argument is required and accepts `"utf8"` and `"utf-8"`.

::: warning Keep stdout clean
Use file writes for artifacts and `console.log` for normal program output. Runtime filesystem errors are written to stderr.
:::

## Copy a File

<!-- @include: ../../.fragments/modules/fs/write-file-copy.md -->
