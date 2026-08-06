---
title: glob
description: Finds files matching a glob pattern.
---

# glob

<SignatureBlock>glob(pattern: string): string[]</SignatureBlock>

Matches file and directory names against a glob pattern. The pattern is
resolved transparently before matching. Supports `*` (matches any characters
except `/`) and `**` (matches any number of directories).

## Example

```tyrus
import { glob } from "tyrus:fs";

const files = glob("*.txt"); // ["a.txt", "b.txt"]
const pyFiles = glob("./src/**/*.ts");
```
