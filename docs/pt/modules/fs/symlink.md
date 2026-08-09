---
title: symlink
description: Creates a symbolic link.
---

# symlink

<SignatureBlock>symlink(original: string, link: string): void throws FsError</SignatureBlock>

Creates a symbolic link at `link` pointing to `original`. On Unix, `original`
can be a file or directory. On Windows, directories require `symlink_dir`.

## Example

```tyrus
import { symlink } from "tyrus:fs";

symlink("./original.txt", "./shortcut.txt");
```
