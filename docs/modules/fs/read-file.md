---
title: readFileSync
description: Read UTF-8 files through the native tyrus:fs module.
---

# readFileSync

`readFileSync` reads a file through the native filesystem module and returns its contents as a string.

```tyrus
import { readFileSync } from "tyrus:fs";

const readme: string = readFileSync("README.md", "utf8");
console.log(readme); // "# project"
```

## Signature

```tyrus
readFileSync(path: string, encoding: string): string
```

`encoding` accepts `"utf8"` and `"utf-8"`.

::: danger Runtime failure
If the file cannot be read, the generated program writes the filesystem error to stderr and exits with a non-zero status.
:::

## With Explicit Types

```tyrus
import { readFileSync } from "tyrus:fs";

const path: string = "config.json";
const contents: string = readFileSync(path, "utf8");

console.log(contents); // "{ ... }"
```
