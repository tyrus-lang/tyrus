---
title: readlink
description: Reads a symbolic link target.
---

# readlink

Returns the target path that a symbolic link points to. If the path is not a
symbolic link or cannot be read, returns an empty string (no error thrown).

<SignatureBlock>readlink(path: string): string</SignatureBlock>

## Example

```tyrus
import { readlink } from "tyrus:fs";

const target = readlink("./link");
console.log(target); // "/path/to/original"
```
