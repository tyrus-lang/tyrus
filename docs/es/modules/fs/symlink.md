---
title: symlink
description: Creates a symbolic link.
---

# symlink

Creates a symbolic link at `link` pointing to `original`. On Unix, `original`
can be a file or directory. On Windows, directories require `symlink_dir`.

<SignatureBlock>symlink(original: string, link: string): void throws FsError</SignatureBlock>

## Example

```tyrus
import { symlink } from "tyrus:fs";

symlink("./original.txt", "./shortcut.txt");
```
