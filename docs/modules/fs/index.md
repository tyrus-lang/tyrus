---
title: tyrus:fs
description: Native synchronous filesystem APIs backed by the tyrus runtime.
---

# tyrus:fs

`tyrus:fs` exposes native filesystem operations backed by Rust `std::fs`. It is synchronous by design today, which makes it simple for scripts, project generators, and command-line tools.

## Imports

<!-- @include: ../../.fragments/modules/fs/imports.md -->

## Functions

| Function | Signature | Purpose |
|----------|-----------|---------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Reads a UTF-8 file into a string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Writes a string to a file. |

::: warning File errors abort the program
Filesystem failures are runtime failures today. They print an error to stderr and exit with a non-zero status.
:::

## Cross-platform paths

Every path passed to `readFileSync`/`writeFileSync` is resolved transparently before it reaches the operating system, with no `path` module import required:

- **Separators**: a backslash written the Windows way (`"data\\file.txt"`) is normalized to a forward slash on Linux/macOS. Windows itself already accepts both natively, so nothing changes there.
- **Relative segments**: `./` and `../` are resolved against the current working directory — `sub/../file.txt` and `file.txt` refer to the same location, and neither requires `sub` to actually exist on disk.

This is a *lexical* resolution — the same semantics as Node's `path.resolve` — not filesystem canonicalization: it never touches the filesystem and never requires the path to already exist. Requiring existence would break every call that creates a new file, which is the common case for `writeFileSync`.

## Example

<!-- @include: ../../.fragments/modules/fs/example.md -->
