---
title: canonicalize
description: Resolves a path to an absolute path.
---

# canonicalize

<SignatureBlock>canonicalize(path: string): string throws FsError</SignatureBlock>

Resolves a path to an absolute, normalized path with all symlinks resolved.
Throws `FsError` if the path does not exist.

## Example

```tyrus
import { canonicalize } from "tyrus:fs";

const abs = canonicalize("./file.txt");
console.log(abs); // "/home/user/project/file.txt"
```
