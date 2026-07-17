---
title: writeFileSync
description: Write UTF-8 files through the native tyrus:fs module.
---

# writeFileSync

`writeFileSync` writes string data to a file through the native filesystem module.

```tyrus
import { writeFileSync } from "tyrus:fs";

writeFileSync("message.txt", "hello from tyrus", "utf8");
```

## Signature

```tyrus
writeFileSync(path: string, data: string, encoding: string): void
```

The `encoding` argument is required and accepts `"utf8"` and `"utf-8"`.

::: warning Keep stdout clean
Use file writes for artifacts and `console.log` for normal program output. Runtime filesystem errors are written to stderr.
:::

## Copy a File

```tyrus
import { readFileSync, writeFileSync } from "tyrus:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
