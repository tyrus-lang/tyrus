---
title: readlink
description: Reads a symbolic link target.
---

# readlink

<SignatureBlock>readlink(path: string): string</SignatureBlock>

Returns the target path that a symbolic link points to. If the path is not a
symbolic link or cannot be read, returns an empty string (no error thrown).

## Example

```tyrus
import { readlink } from "tyrus:fs";

const target = readlink("./link");
console.log(target); // "/path/to/original"
```
