---
title: chown
description: Changes file ownership.
---

# chown

Changes the owner and group of a file or directory. On non-Unix platforms,
this throws `ERR_FS_CHOWN_FAILED`.

<SignatureBlock>chown(path: string, uid: u32, gid: u32): void throws FsError</SignatureBlock>

## Parameters

- `path` — the file path to change.
- `uid` — the new user ID.
- `gid` — the new group ID.

## Example

```tyrus
import { chown } from "tyrus:fs";

// chown requires appropriate privileges
chown("./file.txt", 1000, 1000);
```
