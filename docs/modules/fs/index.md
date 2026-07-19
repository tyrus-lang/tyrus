---
title: tyrus:fs
description: Native synchronous filesystem APIs backed by the tyrus runtime.
---

# tyrus:fs

`tyrus:fs` exposes native filesystem operations backed by Rust `std::fs`. It is synchronous by design today, which makes it simple for scripts, project generators, and command-line tools.

## Imports

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";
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

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
const message: string = readFileSync("message.txt", "utf8");

console.log(message); // "hello from tyrus"
```
