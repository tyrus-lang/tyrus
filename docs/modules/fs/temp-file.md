---
title: tempFile
description: Creates a temporary file and returns its path.
---

# tempFile

<SignatureBlock>tempFile(): string throws FsError</SignatureBlock>

Creates a new temporary file and returns its path. The file exists (empty) on
return and is not automatically cleaned up.

## Example

```tyrus
import { tempFile } from "tyrus:fs";

const path = tempFile();
console.log(path); // "/tmp/tyrus_abc123.tmp"
```
