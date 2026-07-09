---
title: rsts:fs
description: Native synchronous filesystem APIs backed by the rsts runtime.
---

# rsts:fs

`rsts:fs` exposes native filesystem operations backed by Rust `std::fs`. It is synchronous by design today, which makes it simple for scripts, project generators, and command-line tools.

## Imports

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";
```

## Functions

| Function | Signature | Purpose |
|----------|-----------|---------|
| [`readFileSync`](./read-file.md) | `(path: string, encoding: string) => string` | Reads a UTF-8 file into a string. |
| [`writeFileSync`](./write-file.md) | `(path: string, data: string, encoding?: string) => void` | Writes a string to a file. |

::: warning File errors abort the program
Filesystem failures are runtime failures today. They print an error to stderr and exit with a non-zero status.
:::

## Example

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

writeFileSync("message.txt", "hello from rsts", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message);
```
