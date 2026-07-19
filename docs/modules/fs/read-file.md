---
title: readFileSync
description: Read UTF-8 files through the native tyrus:fs module.
---

# readFileSync

`readFileSync` reads a file through the native filesystem module and returns its contents as a string.

<!-- @include: ../../.fragments/modules/fs/basic-usage.md -->

## Signature

<!-- @include: ../../.fragments/modules/fs/signature.md -->

`encoding` accepts `"utf8"` and `"utf-8"`.

::: danger Runtime failure
If the file cannot be read, the generated program writes the filesystem error to stderr and exits with a non-zero status.
:::

## With Explicit Types

<!-- @include: ../../.fragments/modules/fs/with-explicit-types.md -->
