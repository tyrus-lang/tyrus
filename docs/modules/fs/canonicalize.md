---
title: canonicalize
description: Resolves a path to an absolute path.
---

# canonicalize

Resolves a path to an absolute, normalized path with all symlinks resolved.
Throws `FsError` if the path does not exist.

<SignatureBlock>canonicalize(path: string): string throws FsError</SignatureBlock>

## Example

```tyrus
import { canonicalize } from "tyrus:fs";

const abs = canonicalize("./file.txt");
console.log(abs); // "/home/user/project/file.txt"
```
