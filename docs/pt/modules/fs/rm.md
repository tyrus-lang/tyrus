---
title: rm
description: Removes a file or directory.
---

# rm

<SignatureBlock>rm(path: string, options?: RmOptions): void throws FsError</SignatureBlock>

Removes a file or directory. For directories, use `{ recursive: true }` to remove all contents.

## Options

`RmOptions` is an interface with two optional fields:

- `recursive?: boolean` — when `true`, removes directories and all their contents recursively. Defaults to `false`.
- `force?: boolean` — when `true`, silently ignores non-existent paths. Defaults to `false`.

## Example

<!-- @include: ../../../.fragments/modules/fs/rm/basic-usage.md -->
