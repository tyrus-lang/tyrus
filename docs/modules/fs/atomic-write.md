---
title: atomicWrite
description: Writes a file atomically.
---

# atomicWrite

<SignatureBlock>atomicWrite(path: string, data: string): void throws FsError</SignatureBlock>

Writes data to a file atomically by first writing to a temporary file and then
renaming it to the target path. This prevents partial writes in case of
failure.

## Example

```tyrus
import { atomicWrite } from "tyrus:fs";

atomicWrite("./config.json", '{"version": 2}');
```
