---
title: tempDir
description: Returns the system temp directory.
---

# tempDir

<SignatureBlock>tempDir(): TempDir</SignatureBlock>

Returns a `TempDir` struct with a `path` field containing the system's
temporary directory path.

## TempDir fields

| Field | Type | Description |
|-------|------|-------------|
| `path` | `string` | The path to the system temp directory. |

## Example

```tyrus
import { tempDir } from "tyrus:fs";

const dir = tempDir();
console.log(dir.path); // "/tmp"
```
