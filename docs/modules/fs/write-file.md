---
title: writeFileSync
description: Write UTF-8 files through the native rsts:fs module.
---

# writeFileSync

`writeFileSync` writes string data to a file through the native filesystem module.

```rsts
import { writeFileSync } from "rsts:fs";

writeFileSync("message.txt", "hello from rsts", "utf8");
```

## Signature

```typescript
writeFileSync(path: string, data: string, encoding?: string): void
```

The optional `encoding` argument accepts `"utf8"` and `"utf-8"`. When omitted, UTF-8 is used.

::: warning Keep stdout clean
Use file writes for artifacts and `console.log` for normal program output. Runtime filesystem errors are written to stderr.
:::

## Copy a File

```rsts
import { readFileSync, writeFileSync } from "rsts:fs";

const source: string = readFileSync("README.md", "utf8");
writeFileSync("target/readme-copy.md", source, "utf8");
```
