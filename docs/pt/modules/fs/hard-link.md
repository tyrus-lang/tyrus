---
title: hardLink
description: Creates a hard link.
---

# hardLink

Creates a hard link at `link` pointing to `original`. Hard links share the same
inode as the original file.

<SignatureBlock>hardLink(original: string, link: string): void throws FsError</SignatureBlock>

## Example

```tyrus
import { hardLink } from "tyrus:fs";

hardLink("./original.txt", "./hardlink.txt");
```
